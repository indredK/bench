import Foundation

struct DownloadedChannelsMedia {
    let fileURL: URL
    let byteCount: Int64
}

enum ChannelsMediaDownloadError: LocalizedError {
    case invalidMediaURL
    case alreadyRunning
    case badResponse
    case httpStatus(Int)
    case emptyFile
    case incompleteRange
    case invalidMP4
    case saveFailed

    var errorDescription: String? {
        switch self {
        case .invalidMediaURL:
            "视频号返回的媒体地址不符合安全校验，已停止下载。"
        case .alreadyRunning:
            "已有视频号下载任务正在运行。"
        case .badResponse:
            "视频号媒体服务器返回了无法识别的响应。"
        case let .httpStatus(status):
            "视频号媒体服务器返回 HTTP \(status)，下载未完成。"
        case .emptyFile:
            "下载结果为空，未保存文件。"
        case .incompleteRange:
            "服务器只返回了部分视频数据，未保存不完整文件。"
        case .invalidMP4:
            "下载结果不是有效的 MP4 视频，未保存文件。"
        case .saveFailed:
            "无法将视频保存到所选文件夹。"
        }
    }
}

private final class ChannelsRedirectGuard: NSObject, URLSessionTaskDelegate {
    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest,
        completionHandler: @escaping (URLRequest?) -> Void
    ) {
        guard let url = request.url, ChannelsMediaURLPolicy.allows(url) else {
            completionHandler(nil)
            return
        }
        completionHandler(request)
    }
}

@MainActor
final class ChannelsMediaDownloader {
    private var activeSession: URLSession?
    private var redirectGuard: ChannelsRedirectGuard?

    func cancel() {
        activeSession?.invalidateAndCancel()
        activeSession = nil
        redirectGuard = nil
    }

    func download(mediaURL: URL, title: String, to folder: URL) async throws -> DownloadedChannelsMedia {
        guard activeSession == nil else { throw ChannelsMediaDownloadError.alreadyRunning }
        guard ChannelsMediaURLPolicy.allows(mediaURL) else { throw ChannelsMediaDownloadError.invalidMediaURL }

        let configuration = URLSessionConfiguration.ephemeral
        configuration.httpCookieStorage = nil
        configuration.httpCookieAcceptPolicy = .never
        configuration.httpShouldSetCookies = false
        configuration.urlCache = nil
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.timeoutIntervalForRequest = 45
        configuration.timeoutIntervalForResource = 900

        let redirectGuard = ChannelsRedirectGuard()
        self.redirectGuard = redirectGuard
        let session = URLSession(configuration: configuration, delegate: redirectGuard, delegateQueue: nil)
        activeSession = session
        defer {
            session.finishTasksAndInvalidate()
            if activeSession === session { activeSession = nil }
            if self.redirectGuard === redirectGuard { self.redirectGuard = nil }
        }

        var request = URLRequest(url: mediaURL, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 45)
        request.httpMethod = "GET"
        request.setValue(ChannelsFeedService.userAgent, forHTTPHeaderField: "User-Agent")
        request.setValue("https://channels.weixin.qq.com/", forHTTPHeaderField: "Referer")
        request.setValue("video/mp4,application/octet-stream;q=0.9,*/*;q=0.5", forHTTPHeaderField: "Accept")

        let (temporaryURL, response): (URL, URLResponse)
        do {
            (temporaryURL, response) = try await session.download(for: request)
        } catch {
            if (error as? URLError)?.code == .cancelled { throw CancellationError() }
            throw error
        }

        guard let http = response as? HTTPURLResponse else { throw ChannelsMediaDownloadError.badResponse }
        guard let finalURL = response.url, ChannelsMediaURLPolicy.allows(finalURL) else {
            throw ChannelsMediaDownloadError.invalidMediaURL
        }
        guard http.statusCode == 200 || http.statusCode == 206 else {
            throw ChannelsMediaDownloadError.httpStatus(http.statusCode)
        }
        guard let attributes = try? FileManager.default.attributesOfItem(atPath: temporaryURL.path),
              let size = attributes[.size] as? NSNumber,
              size.int64Value > 0 else {
            throw ChannelsMediaDownloadError.emptyFile
        }
        if http.statusCode == 206 {
            guard Self.isCompleteRange(http.value(forHTTPHeaderField: "Content-Range"), byteCount: size.int64Value) else {
                throw ChannelsMediaDownloadError.incompleteRange
            }
        }
        guard Self.isMP4File(temporaryURL) else { throw ChannelsMediaDownloadError.invalidMP4 }

        let fileManager = FileManager.default
        guard fileManager.fileExists(atPath: folder.path) else { throw ChannelsMediaDownloadError.saveFailed }
        let destination = Self.uniqueDestination(in: folder, title: title)
        do {
            try fileManager.moveItem(at: temporaryURL, to: destination)
        } catch {
            throw ChannelsMediaDownloadError.saveFailed
        }
        return DownloadedChannelsMedia(fileURL: destination, byteCount: size.int64Value)
    }

    private static func isCompleteRange(_ value: String?, byteCount: Int64) -> Bool {
        guard let value,
              let match = value.range(of: #"^bytes (\d+)-(\d+)/(\d+)$"#, options: .regularExpression) else {
            return false
        }
        let parts = value[match].dropFirst("bytes ".count).split(whereSeparator: { $0 == "-" || $0 == "/" })
        guard parts.count == 3,
              let start = Int64(parts[0]), let end = Int64(parts[1]), let total = Int64(parts[2]) else {
            return false
        }
        return start == 0 && end + 1 == total && byteCount == total
    }

    private static func isMP4File(_ url: URL) -> Bool {
        guard let handle = try? FileHandle(forReadingFrom: url) else { return false }
        defer { try? handle.close() }
        guard let header = try? handle.read(upToCount: 64) else { return false }
        return header.range(of: Data("ftyp".utf8)) != nil
    }

    private static func uniqueDestination(in folder: URL, title: String) -> URL {
        let allowed = CharacterSet.alphanumerics.union(CharacterSet(charactersIn: " _-()[]"))
        let filtered = String(title.unicodeScalars.map { allowed.contains($0) ? Character($0) : "_" })
            .split(whereSeparator: \.isWhitespace)
            .joined(separator: " ")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let safeTitle = String((filtered.isEmpty ? "视频号视频" : filtered).prefix(80))
        var candidate = folder.appendingPathComponent(safeTitle).appendingPathExtension("mp4")
        var suffix = 2
        while FileManager.default.fileExists(atPath: candidate.path) {
            candidate = folder.appendingPathComponent("\(safeTitle) (\(suffix))").appendingPathExtension("mp4")
            suffix += 1
        }
        return candidate
    }
}
