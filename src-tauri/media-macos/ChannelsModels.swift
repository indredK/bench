import Foundation

enum ChannelsResolveError: LocalizedError {
    case invalidLink
    case profileLink
    case invalidResponse
    case network(String)
    case server(String)
    case noVideo(String?)

    var errorDescription: String? {
        switch self {
        case .invalidLink:
            "视频号链接格式不正确。请粘贴微信「分享 → 复制链接」得到的 HTTPS 链接。"
        case .profileLink:
            "这是视频号频道主页链接，只能读取作品信息。请在微信里打开具体视频，点「分享 → 复制链接」，再粘贴新链接。"
        case .invalidResponse:
            "视频号接口返回了无法识别的数据，请稍后重试。"
        case let .network(message):
            "网络请求失败：\(message)"
        case let .server(message):
            message.isEmpty ? "视频号接口返回错误，请稍后重试。" : message
        case let .noVideo(message):
            message ?? "这个链接里没有可下载的视频文件。Token 可能已过期，请在微信里重新分享视频并复制新链接。"
        }
    }
}

enum ChannelsLinkKind: Equatable, Sendable {
    case feed(token: String, exportID: String)
    case profile(token: String, shortURI: String)
}

struct ParsedChannelsLink: Equatable, Sendable {
    let kind: ChannelsLinkKind
    let raw: String

    var token: String {
        switch kind {
        case let .feed(token, _): token
        case let .profile(token, _): token
        }
    }

    var exportID: String? {
        if case let .feed(_, exportID) = kind { return exportID }
        return nil
    }

    var isVideoLink: Bool {
        if case .feed = kind { return true }
        return false
    }
}

enum ChannelsLinkParser {
    private static let tokenPattern = #"(?:[?&]|\s|^)token=([^&\s]+)"#
    private static let eidPattern = #"(?:[?&]|^)eid=([^&\s]+)"#
    private static let idPattern = #"(?:[?&]|^)id=([A-Za-z0-9_-]+)"#
    private static let exportPattern = #"(export/[A-Za-z0-9_\-+/=%]+)"#
    private static let shortURIPattern = #"^[A-Za-z0-9_-]{5,64}$"#

    static func parse(_ raw: String) -> ParsedChannelsLink? {
        let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty, text.count <= 4096 else { return nil }
        if let parsed = parseStructuredURL(text) { return parsed }
        // 完整 URL 但不是视频号域名时不再按散文本猜测，避免把别站参数当成视频号链接。
        if text.contains("://") { return nil }
        return parseLooseText(text)
    }

    private static func parseStructuredURL(_ text: String) -> ParsedChannelsLink? {
        guard let components = URLComponents(string: text),
              components.scheme?.lowercased() == "https",
              components.user == nil,
              components.password == nil,
              components.host?.lowercased() == "channels.weixin.qq.com" else {
            return nil
        }
        let items = components.queryItems ?? []
        let token = items.first { $0.name == "token" }?.value ?? ""

        if let eid = items.first(where: { $0.name == "eid" })?.value, !eid.isEmpty {
            return ParsedChannelsLink(kind: .feed(token: token, exportID: eid), raw: text)
        }
        if let shortURI = items.first(where: { $0.name == "id" })?.value, !shortURI.isEmpty {
            return ParsedChannelsLink(kind: .profile(token: token, shortURI: shortURI), raw: text)
        }
        return nil
    }

    /// 兼容从聊天里复制出来的整段文字，或只粘贴了 export/短 ID 的情况。
    private static func parseLooseText(_ text: String) -> ParsedChannelsLink? {
        let token = decode(firstMatch(tokenPattern, in: text) ?? "")

        if let rawEID = firstMatch(eidPattern, in: text) {
            let exportID = decode(rawEID)
            if !exportID.isEmpty {
                return ParsedChannelsLink(kind: .feed(token: token, exportID: exportID), raw: text)
            }
        }

        if text.range(of: "/sph", options: .caseInsensitive) != nil,
           let shortURI = firstMatch(idPattern, in: text) {
            return ParsedChannelsLink(kind: .profile(token: token, shortURI: shortURI), raw: text)
        }

        if let rawExport = firstMatch(exportPattern, in: text) {
            let exportID = decode(rawExport)
            if !exportID.isEmpty {
                return ParsedChannelsLink(kind: .feed(token: token, exportID: exportID), raw: text)
            }
        }

        if text.range(of: shortURIPattern, options: .regularExpression) != nil {
            return ParsedChannelsLink(kind: .profile(token: token, shortURI: text), raw: text)
        }
        return nil
    }

    private static func firstMatch(_ pattern: String, in text: String) -> String? {
        guard let regex = try? NSRegularExpression(pattern: pattern, options: [.caseInsensitive]) else {
            return nil
        }
        let range = NSRange(text.startIndex..<text.endIndex, in: text)
        guard let match = regex.firstMatch(in: text, options: [], range: range),
              match.numberOfRanges > 1,
              let matchRange = Range(match.range(at: 1), in: text) else {
            return nil
        }
        return String(text[matchRange])
    }

    private static func decode(_ value: String) -> String {
        value.removingPercentEncoding ?? value
    }
}

struct ChannelsQualityOption: Equatable, Sendable {
    let id: String
    let title: String
    let note: String
    let url: URL
}

struct ChannelsFeed: Equatable, Sendable {
    let title: String
    let author: String
    let coverURL: URL?
    let createDate: Date?
    let h264URL: URL?
    let h265URL: URL?
    let genericURL: URL?

    var qualityOptions: [ChannelsQualityOption] {
        var options: [ChannelsQualityOption] = []
        if let h264URL {
            options.append(ChannelsQualityOption(
                id: "channels-h264", title: "H.264", note: "兼容性最好", url: h264URL
            ))
        }
        if let h265URL {
            options.append(ChannelsQualityOption(
                id: "channels-h265", title: "H.265", note: "体积更小", url: h265URL
            ))
        }
        if options.isEmpty, let genericURL {
            options.append(ChannelsQualityOption(
                id: "channels-h264", title: "原始画质", note: "接口只返回一个视频地址", url: genericURL
            ))
        }
        return options
    }

    var suggestedFilename: String {
        var base = title.components(separatedBy: .newlines).first ?? title
        let illegal = CharacterSet(charactersIn: "/\\:?%*|\"<>")
        base = base.components(separatedBy: illegal).joined(separator: " ")
        base = base.replacingOccurrences(of: "  ", with: " ")
        base = base.trimmingCharacters(in: .whitespacesAndNewlines)
        if base.isEmpty {
            base = author.isEmpty ? "视频号视频" : "\(author) 的视频号视频"
        }
        if base.count > 80 { base = String(base.prefix(80)) }
        if !base.lowercased().hasSuffix(".mp4") { base += ".mp4" }
        return base
    }
}

struct ChannelsResolveResult: Sendable {
    let feed: ChannelsFeed?
    let requiresVideoLink: Bool
    let message: String?
}

enum ChannelsMediaURLPolicy {
    static func allows(_ url: URL) -> Bool {
        guard url.scheme?.lowercased() == "https",
              url.user == nil,
              url.password == nil,
              url.port == nil || url.port == 443,
              let host = url.host?.lowercased() else {
            return false
        }
        return host == "qq.com" || host.hasSuffix(".qq.com")
    }
}
