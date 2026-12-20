import Foundation

enum DouyinLinkResolver {
    static func videoID(in url: URL) -> String? {
        guard url.scheme?.lowercased() == "https", url.user == nil, url.password == nil,
              url.port == nil || url.port == 443, VideoPlatform.match(url: url) == .douyin,
              let components = URLComponents(url: url, resolvingAgainstBaseURL: false) else { return nil }
        let path = components.path.split(separator: "/").map(String.init)
        let candidate: String?
        if path.count == 2 && path[0] == "video" {
            candidate = path[1]
        } else if path.count == 3 && path[0] == "share" && path[1] == "video" {
            candidate = path[2]
        } else if components.host?.lowercased() == "www.douyin.com",
                  components.path == "/jingxuan" || components.path.hasPrefix("/user/") {
            candidate = components.queryItems?.first(where: { $0.name == "modal_id" })?.value
        } else {
            candidate = nil
        }
        guard let candidate, candidate.range(of: #"^[0-9]{10,25}$"#, options: .regularExpression) != nil else { return nil }
        return candidate
    }

    static func resolve(_ url: URL) async throws -> String {
        if let id = videoID(in: url) { return id }
        guard url.scheme?.lowercased() == "https", url.host?.lowercased() == "v.douyin.com",
              url.user == nil, url.password == nil, url.port == nil || url.port == 443 else {
            throw YtDlpCommandError.failed("未识别到单条抖音视频，请检查链接。")
        }
        let guardDelegate = RedirectGuard()
        let config = URLSessionConfiguration.ephemeral
        config.httpCookieStorage = nil
        config.httpShouldSetCookies = false
        config.timeoutIntervalForRequest = 20
        let session = URLSession(configuration: config, delegate: guardDelegate, delegateQueue: nil)
        defer { session.invalidateAndCancel() }
        var request = URLRequest(url: url)
        request.httpMethod = "GET"
        let (_, response) = try await session.data(for: request)
        if let id = guardDelegate.foundID ?? response.url.flatMap(videoID(in:)) { return id }
        throw YtDlpCommandError.failed("短链接未跳转到可识别的抖音视频，或遇到平台验证。")
    }

    private final class RedirectGuard: NSObject, URLSessionTaskDelegate, @unchecked Sendable {
        private let lock = NSLock()
        private var storedID: String?
        private var redirects = 0
        var foundID: String? { lock.withLock { storedID } }

        func urlSession(_ session: URLSession, task: URLSessionTask,
                        willPerformHTTPRedirection response: HTTPURLResponse,
                        newRequest request: URLRequest,
                        completionHandler: @escaping (URLRequest?) -> Void) {
            guard let url = request.url, url.scheme?.lowercased() == "https",
                  url.user == nil, url.password == nil, url.port == nil || url.port == 443,
                  VideoPlatform.match(url: url) == .douyin else { completionHandler(nil); return }
            if let id = DouyinLinkResolver.videoID(in: url) {
                lock.withLock { storedID = id }
                completionHandler(nil)
                return
            }
            let allowed = lock.withLock { redirects += 1; return redirects <= 8 }
            completionHandler(allowed ? request : nil)
        }
    }
}
