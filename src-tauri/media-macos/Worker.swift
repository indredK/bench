import AppKit
import Foundation

enum YtDlpCommandError: Error { case failed(String), processAlreadyRunning }

@main
struct MediaWorker {
    @MainActor static func main() {
        NSApplication.shared.setActivationPolicy(.prohibited)
        Task { @MainActor in
            do {
                try await run()
                exit(0)
            } catch { exit(1) }
        }
        NSApplication.shared.run()
    }

    @MainActor static func run() async throws {
        let args = CommandLine.arguments
        guard args.count == 3,
              let data = try FileHandle.standardInput.read(upToCount: 8193), data.count <= 8192,
              let text = String(data: data, encoding: .utf8), let url = URL(string: text),
              url.scheme == "https", url.user == nil, url.password == nil,
              url.port == nil || url.port == 443 else { throw URLError(.badURL) }
        let folder = URL(fileURLWithPath: args[1], isDirectory: true)
        switch VideoPlatform.match(url: url) {
        case .douyin:
            let id = try await DouyinLinkResolver.resolve(url)
            let source = DouyinPlaybackPageExtractor()
            let info = try await source.extract(videoID: id)
            let options = VideoQuality.douyinOptions(from: info.formats)
            let option = args[2] == "compact" ? options.last : options.first
            guard info.awemeID == id, let media = option?.directURL,
                  let page = URL(string: "https://www.douyin.com/video/" + id) else { throw URLError(.badURL) }
            _ = try await DouyinMediaDownloader().download(mediaURL: media, videoID: id, title: info.title, videoPageURL: page, to: folder)
        case .channels:
            guard let link = ChannelsLinkParser.parse(text), link.exportID != nil, !link.token.isEmpty else { throw URLError(.badURL) }
            let result = try await ChannelsFeedService().resolve(link)
            guard !result.requiresVideoLink, let feed = result.feed,
                  let option = args[2] == "compact" ? feed.qualityOptions.last : feed.qualityOptions.first else { throw URLError(.badServerResponse) }
            _ = try await ChannelsMediaDownloader().download(mediaURL: option.url, title: feed.title, to: folder)
        default: throw URLError(.unsupportedURL)
        }
    }
}
