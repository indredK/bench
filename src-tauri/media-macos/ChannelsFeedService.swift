import Foundation

@MainActor
final class ChannelsFeedService {
    static let userAgent = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36"

    private static let endpoint = URL(string: "https://channels.weixin.qq.com/finder-preview/api/feed/get_feed_info")!
    private var activeSession: URLSession?

    func resolve(_ link: ParsedChannelsLink) async throws -> ChannelsResolveResult {
        guard activeSession == nil else { throw ChannelsResolveError.network("已有视频号请求正在运行。") }

        let configuration = URLSessionConfiguration.ephemeral
        configuration.httpCookieStorage = nil
        configuration.httpCookieAcceptPolicy = .never
        configuration.httpShouldSetCookies = false
        configuration.urlCache = nil
        configuration.timeoutIntervalForRequest = 25
        configuration.timeoutIntervalForResource = 60
        let session = URLSession(configuration: configuration)
        activeSession = session
        defer {
            session.finishTasksAndInvalidate()
            if activeSession === session { activeSession = nil }
        }

        switch link.kind {
        case let .feed(token, exportID):
            let json = try await request(session: session, token: token, exportID: exportID, shortURI: nil)
            let parsed = parse(json)
            if let feed = parsed.feed, !feed.qualityOptions.isEmpty {
                return ChannelsResolveResult(feed: feed, requiresVideoLink: false, message: nil)
            }
            let fallback = parsed.errorTitle
                ?? "这个链接里没有可用的视频 Token（可能已过期，或链接不完整）。请在微信里重新分享视频并复制新链接。"
            return ChannelsResolveResult(feed: parsed.feed, requiresVideoLink: true, message: fallback)

        case let .profile(token, shortURI):
            let json = try await request(session: session, token: token, exportID: nil, shortURI: shortURI)
            let parsed = parse(json)
            if let feed = parsed.feed, !feed.qualityOptions.isEmpty {
                return ChannelsResolveResult(feed: feed, requiresVideoLink: false, message: nil)
            }
            if let dynamicID = parsed.dynamicExportID, !dynamicID.isEmpty,
               let secondJSON = try? await request(session: session, token: token, exportID: dynamicID, shortURI: nil) {
                let second = parse(secondJSON)
                if let feed = second.feed, !feed.qualityOptions.isEmpty {
                    return ChannelsResolveResult(feed: feed, requiresVideoLink: false, message: nil)
                }
            }
            let message = parsed.feed == nil
                ? "没有读取到该频道的作品信息，请确认链接是否有效。"
                : "这是频道主页链接，只能读取最新作品信息。视频号不开放直接下载，需要在微信中打开该视频，点「分享 → 复制链接」，再把新链接粘贴到这里。"
            return ChannelsResolveResult(feed: parsed.feed, requiresVideoLink: true, message: message)
        }
    }

    func cancel() {
        activeSession?.invalidateAndCancel()
        activeSession = nil
    }

    private func request(
        session: URLSession,
        token: String,
        exportID: String?,
        shortURI: String?
    ) async throws -> [String: Any] {
        var payload: [String: Any] = ["baseReq": ["generalToken": token]]
        if let exportID { payload["exportId"] = exportID }
        if let shortURI { payload["shortUri"] = shortURI }

        var request = URLRequest(url: Self.endpoint, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 25)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.setValue(Self.userAgent, forHTTPHeaderField: "User-Agent")
        request.setValue("https://channels.weixin.qq.com", forHTTPHeaderField: "Origin")
        request.setValue("https://channels.weixin.qq.com/finder-preview/pages/feed", forHTTPHeaderField: "Referer")
        request.httpBody = try JSONSerialization.data(withJSONObject: payload)

        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await session.data(for: request)
        } catch {
            if error is CancellationError || (error as? URLError)?.code == .cancelled {
                throw CancellationError()
            }
            throw ChannelsResolveError.network(error.localizedDescription)
        }

        guard let http = response as? HTTPURLResponse,
              (200...299).contains(http.statusCode) else {
            throw ChannelsResolveError.server("视频号接口暂时不可用（HTTP \((response as? HTTPURLResponse)?.statusCode ?? -1)）。")
        }
        guard let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw ChannelsResolveError.invalidResponse
        }
        if let error = json["error"] as? [String: Any] {
            throw ChannelsResolveError.server((error["message"] as? String) ?? "请求异常")
        }
        if let code = json["errCode"] as? Int, code != 0 {
            let message = (json["errMsg"] as? String) ?? ""
            throw ChannelsResolveError.server(message.isEmpty ? "接口错误（errCode \(code)）" : message)
        }
        return json
    }

    private struct ParsedResponse {
        var feed: ChannelsFeed?
        var dynamicExportID: String?
        var errorTitle: String?
    }

    private func parse(_ json: [String: Any]) -> ParsedResponse {
        guard let data = json["data"] as? [String: Any] else { return ParsedResponse() }

        let feedInfo = data["feedInfo"] as? [String: Any] ?? [:]
        let authorInfo = data["authorInfo"] as? [String: Any] ?? [:]
        let sceneInfo = data["sceneInfo"] as? [String: Any] ?? [:]

        var errorTitle: String?
        if let errorMessage = data["errMsg"] as? [String: Any],
           let type = errorMessage["type"] as? Int, type != 0 {
            errorTitle = errorMessage["title"] as? String
        }

        guard !feedInfo.isEmpty else {
            return ParsedResponse(feed: nil, dynamicExportID: sceneInfo["dynamicExportId"] as? String, errorTitle: errorTitle)
        }

        var title = (feedInfo["description"] as? String ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if title.isEmpty { title = "视频号视频" }

        let h264 = videoURL(in: feedInfo["h264VideoInfo"])
        let h265 = videoURL(in: feedInfo["h265VideoInfo"])
        let generic = videoURL(string: feedInfo["videoUrl"] as? String)

        let createTime = feedInfo["createtime"] as? Double
            ?? (feedInfo["createtime"] as? Int).map(Double.init)
            ?? 0

        let feed = ChannelsFeed(
            title: title,
            author: (authorInfo["nickname"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? "视频号作者",
            coverURL: videoURL(string: feedInfo["coverUrl"] as? String),
            createDate: createTime > 0 ? Date(timeIntervalSince1970: createTime) : nil,
            h264URL: h264,
            h265URL: h265,
            genericURL: generic
        )
        return ParsedResponse(feed: feed, dynamicExportID: sceneInfo["dynamicExportId"] as? String, errorTitle: errorTitle)
    }

    private func videoURL(in info: Any?) -> URL? {
        guard let dict = info as? [String: Any] else { return nil }
        return videoURL(string: dict["videoUrl"] as? String)
    }

    private func videoURL(string: String?) -> URL? {
        guard var string, !string.isEmpty else { return nil }
        if string.hasPrefix("http://") {
            string = "https://" + string.dropFirst("http://".count)
        }
        guard let url = URL(string: string), ChannelsMediaURLPolicy.allows(url) else { return nil }
        return url
    }
}
