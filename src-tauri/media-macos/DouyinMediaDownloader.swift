import Foundation

struct DownloadedDouyinMedia {
    let fileURL: URL
    let byteCount: Int64
}

enum DouyinMediaDownloadError: LocalizedError {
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
            "抖音返回的媒体地址不符合安全校验，已停止下载。"
        case .alreadyRunning:
            "已有媒体下载任务正在运行。"
        case .badResponse:
            "媒体服务器返回了无法识别的响应。"
        case let .httpStatus(status):
            "媒体服务器返回 HTTP \(status)，下载未完成。"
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

private final class DouyinRedirectGuard: NSObject, URLSessionTaskDelegate {
    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest,
        completionHandler: @escaping (URLRequest?) -> Void
    ) {
        guard let url = request.url, DouyinMediaURLPolicy.allows(url) else {
            completionHandler(nil)
            return
        }
        completionHandler(request)
    }
}

@MainActor
final class DouyinMediaDownloader {
    private var activeSession: URLSession?
    private var redirectGuard: DouyinRedirectGuard?

    func cancel() {
        activeSession?.invalidateAndCancel()
        activeSession = nil
        redirectGuard = nil
    }

    func download(
        mediaURL: URL,
        videoID: String,
        title: String,
        videoPageURL: URL,
        to folder: URL
    ) async throws -> DownloadedDouyinMedia {
        guard activeSession == nil else { throw DouyinMediaDownloadError.alreadyRunning }
        guard isAllowedMediaURL(mediaURL),
              videoID.range(of: #"^[0-9]{10,}$"#, options: .regularExpression) != nil,
              videoPageURL.scheme?.lowercased() == "https",
              VideoPlatform.match(url: videoPageURL) == .douyin else {
            throw DouyinMediaDownloadError.invalidMediaURL
        }

        let configuration = URLSessionConfiguration.ephemeral
        configuration.httpCookieStorage = nil
        configuration.httpCookieAcceptPolicy = .never
        configuration.httpShouldSetCookies = false
        configuration.urlCache = nil
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.timeoutIntervalForRequest = 45
        configuration.timeoutIntervalForResource = 900

        let redirectGuard = DouyinRedirectGuard()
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
        request.setValue(videoPageURL.absoluteString, forHTTPHeaderField: "Referer")
        request.setValue("video/mp4,application/octet-stream;q=0.9,*/*;q=0.5", forHTTPHeaderField: "Accept")

        let (temporaryURL, response): (URL, URLResponse)
        do {
            (temporaryURL, response) = try await session.download(for: request)
        } catch {
            if (error as? URLError)?.code == .cancelled { throw CancellationError() }
            throw error
        }

        guard let http = response as? HTTPURLResponse else { throw DouyinMediaDownloadError.badResponse }
        guard let finalURL = response.url, isAllowedMediaURL(finalURL) else {
            throw DouyinMediaDownloadError.invalidMediaURL
        }
        guard http.statusCode == 200 || http.statusCode == 206 else {
            throw DouyinMediaDownloadError.httpStatus(http.statusCode)
        }
        guard let attributes = try? FileManager.default.attributesOfItem(atPath: temporaryURL.path),
              let size = attributes[.size] as? NSNumber,
              size.int64Value > 0 else {
            throw DouyinMediaDownloadError.emptyFile
        }

        if http.statusCode == 206 {
            guard Self.isCompleteRange(http.value(forHTTPHeaderField: "Content-Range"), byteCount: size.int64Value) else {
                throw DouyinMediaDownloadError.incompleteRange
            }
        }

        guard Self.isMP4File(temporaryURL) else { throw DouyinMediaDownloadError.invalidMP4 }

        let fileManager = FileManager.default
        guard fileManager.fileExists(atPath: folder.path) else { throw DouyinMediaDownloadError.saveFailed }
        let destination = Self.uniqueDestination(in: folder, title: title, videoID: videoID)
        do {
            try fileManager.moveItem(at: temporaryURL, to: destination)
        } catch {
            throw DouyinMediaDownloadError.saveFailed
        }
        return DownloadedDouyinMedia(fileURL: destination, byteCount: size.int64Value)
    }

    private func isAllowedMediaURL(_ url: URL) -> Bool {
        DouyinMediaURLPolicy.allows(url)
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

    private static func uniqueDestination(in folder: URL, title: String, videoID: String) -> URL {
        let allowed = CharacterSet.alphanumerics.union(CharacterSet(charactersIn: " _-()[]"))
        let filtered = String(title.unicodeScalars.map { allowed.contains($0) ? Character($0) : "_" })
            .split(whereSeparator: \.isWhitespace)
            .joined(separator: " ")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let safeTitle = String((filtered.isEmpty ? "douyin" : filtered).prefix(80))
        let base = "\(safeTitle) [\(videoID)]"
        var candidate = folder.appendingPathComponent(base).appendingPathExtension("mp4")
        var suffix = 2
        while FileManager.default.fileExists(atPath: candidate.path) {
            candidate = folder.appendingPathComponent("\(base) (\(suffix))").appendingPathExtension("mp4")
            suffix += 1
        }
        return candidate
    }
}
