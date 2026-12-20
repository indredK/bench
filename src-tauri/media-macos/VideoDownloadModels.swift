import Foundation

struct VideoDownloadRecord: Identifiable, Codable, Hashable, Sendable {
    let id: UUID
    let title: String
    let platform: String
    let quality: String
    let path: String
    let date: Date
}

enum VideoPlatform: String {
    case douyin = "抖音"
    case bilibili = "B 站"
    case channels = "视频号"

    static func match(url: URL) -> VideoPlatform? {
        guard let host = url.host?.lowercased() else { return nil }
        if host == "douyin.com" || host.hasSuffix(".douyin.com")
            || host == "iesdouyin.com" || host.hasSuffix(".iesdouyin.com") {
            return .douyin
        }
        if host == "bilibili.com" || host.hasSuffix(".bilibili.com") || host == "b23.tv" {
            return .bilibili
        }
        if host == "channels.weixin.qq.com" {
            return .channels
        }
        return nil
    }
}

enum DouyinMediaURLPolicy {
    static func allows(_ url: URL) -> Bool {
        guard url.scheme?.lowercased() == "https", url.user == nil, url.password == nil,
              url.port == nil || url.port == 443, let host = url.host?.lowercased() else { return false }
        return host == "douyinvod.com" || host.hasSuffix(".douyinvod.com")
            || host == "v5-dy-ov-experiment.zjcdn.com"
            || host == "v5-hl-zenl-ov.zjcdn.com"
    }
}

struct VideoQuality: Identifiable, Hashable {
    let id: String
    let title: String
    let formatSelector: String
    let directURL: URL?
    let note: String

    init(id: String, title: String, formatSelector: String, directURL: URL?, note: String = "") {
        self.id = id
        self.title = title
        self.formatSelector = formatSelector
        self.directURL = directURL
        self.note = note
    }

    static let bestAvailable = VideoQuality(
        id: "best",
        title: "最高可用画质",
        formatSelector: "bv*+ba/b",
        directURL: nil
    )

    static func options(from formats: [YtDlpFormat]) -> [VideoQuality] {
        let heights = formats
            .filter { $0.isVideo && ($0.height ?? 0) > 0 }
            .compactMap(\.height)
        let uniqueHeights = Set(heights).sorted(by: >)
        let resolutionOptions = uniqueHeights.map { height in
            VideoQuality(
                id: "height-\(height)",
                title: "\(height)p",
                formatSelector: "bv*[height=\(height)]+ba/b[height=\(height)]",
                directURL: nil
            )
        }
        return [Self.bestAvailable] + resolutionOptions
    }

    static func douyinOptions(from formats: [DouyinPageFormat]) -> [VideoQuality] {
        let usable = formats.compactMap { format -> (VideoQuality, Int, Int)? in
            guard let width = format.width, width > 0,
                  let height = format.height, height > 0,
                  let bitrate = format.bitrate, bitrate > 0,
                  let rawURL = format.url,
                  let url = URL(string: rawURL),
                  DouyinMediaURLPolicy.allows(url) else {
                return nil
            }
            let quality = VideoQuality(
                id: "douyin-\(width)x\(height)-\(bitrate)",
                title: "\(min(width, height))p（\(width)×\(height)）",
                formatSelector: "",
                directURL: url
            )
            return (quality, width * height, bitrate)
        }

        let bestByResolution = Dictionary(grouping: usable, by: { "\($0.0.title)" })
            .values
            .compactMap { $0.max { lhs, rhs in lhs.2 < rhs.2 } }
            .sorted { lhs, rhs in
                lhs.1 == rhs.1 ? lhs.2 > rhs.2 : lhs.1 > rhs.1
            }
        guard let best = bestByResolution.first?.0 else { return [] }

        let bestOption = VideoQuality(
            id: "best",
            title: "最高可用画质",
            formatSelector: "",
            directURL: best.directURL
        )
        return [bestOption] + bestByResolution.map(\.0)
    }
}

struct DouyinPageInfo: Decodable {
    let awemeID: String
    let title: String
    let duration: Double?
    let formats: [DouyinPageFormat]

    enum CodingKeys: String, CodingKey {
        case awemeID = "awemeID"
        case title
        case duration
        case formats
    }
}

struct DouyinPageFormat: Decodable {
    let gearName: String?
    let width: Int?
    let height: Int?
    let bitrate: Int?
    let sizeBytes: Int64?
    let codec: String?
    let url: String?

    enum CodingKeys: String, CodingKey {
        case gearName
        case width
        case height
        case bitrate
        case sizeBytes
        case codec
        case url
    }
}

struct YtDlpMediaInfo: Decodable {
    let id: String?
    let title: String?
    let extractorKey: String?
    let webpageURL: String?
    let formats: [YtDlpFormat]?

    enum CodingKeys: String, CodingKey {
        case id
        case title
        case extractorKey = "extractor_key"
        case webpageURL = "webpage_url"
        case formats
    }
}

struct YtDlpFormat: Decodable {
    let formatId: String?
    let width: Int?
    let height: Int?
    let fps: Double?
    let videoCodec: String?
    let audioCodec: String?
    let ext: String?

    var isVideo: Bool {
        guard let videoCodec else { return height != nil }
        return videoCodec != "none"
    }

    enum CodingKeys: String, CodingKey {
        case formatId = "format_id"
        case width
        case height
        case fps
        case videoCodec = "vcodec"
        case audioCodec = "acodec"
        case ext
    }
}
