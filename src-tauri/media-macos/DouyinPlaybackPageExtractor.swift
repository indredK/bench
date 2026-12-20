import AppKit
import Foundation
import WebKit

enum DouyinPlaybackPageError: LocalizedError {
    case invalidVideoID
    case timedOut
    case pageFailed(domain: String, code: Int)
    case blockedNavigation(String)
    case noPlayableFormats

    var errorDescription: String? {
        switch self {
        case .invalidVideoID:
            "抖音视频编号无效。"
        case .timedOut:
            "抖音公开播放页未在限定时间内返回画质信息。"
        case let .pageFailed(domain, code):
            "无法打开抖音公开播放页（\(domain) \(code)）。遇到安全验证或登录要求时会停止，不尝试绕过。"
        case let .blockedNavigation(reason):
            "抖音公开播放页导航被安全策略拦截（\(reason)）。"
        case .noPlayableFormats:
            "抖音公开播放页没有返回可用的视频格式。"
        }
    }
}

@MainActor
final class DouyinPlaybackPageExtractor: NSObject, WKScriptMessageHandler {
    private static let handlerName = "localToolboxVideoInfo"
    private static let timeout: Duration = .seconds(25)

    private var webView: WKWebView?
    private var continuation: CheckedContinuation<DouyinPageInfo, Error>?
    private var timeoutTask: Task<Void, Never>?

    func extract(videoID: String) async throws -> DouyinPageInfo {
        guard videoID.range(of: #"^[0-9]{10,}$"#, options: .regularExpression) != nil else {
            throw DouyinPlaybackPageError.invalidVideoID
        }

        return try await withCheckedThrowingContinuation { continuation in
            guard self.continuation == nil else {
                continuation.resume(throwing: YtDlpCommandError.processAlreadyRunning)
                return
            }
            self.continuation = continuation
            makePlaybackPage(videoID: videoID)
            timeoutTask = Task { [weak self] in
                do {
                    try await Task.sleep(for: Self.timeout)
                } catch {
                    return
                }
                self?.finish(.failure(DouyinPlaybackPageError.timedOut))
            }
        }
    }

    func cancel() {
        finish(.failure(CancellationError()))
    }

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        guard message.name == Self.handlerName,
              let data = try? JSONSerialization.data(withJSONObject: message.body),
              let info = try? JSONDecoder().decode(DouyinPageInfo.self, from: data),
              info.formats.contains(where: { $0.url != nil }) else {
            return
        }
        finish(.success(info))
    }

    private func makePlaybackPage(videoID: String) {
        let contentController = WKUserContentController()
        contentController.add(self, name: Self.handlerName)
        contentController.addUserScript(WKUserScript(
            source: Self.captureScript(videoID: videoID, handlerName: Self.handlerName),
            injectionTime: .atDocumentStart,
            forMainFrameOnly: true
        ))

        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .nonPersistent()
        configuration.userContentController = contentController

        let webView = WKWebView(frame: CGRect(x: 0, y: 0, width: 1024, height: 768), configuration: configuration)
        webView.isHidden = true
        webView.navigationDelegate = self
        self.webView = webView
        if let hostView = NSApp.keyWindow?.contentView {
            hostView.addSubview(webView)
        }

        var components = URLComponents()
        components.scheme = "https"
        components.host = "www.douyin.com"
        components.path = "/video/\(videoID)"
        guard let url = components.url else {
            finish(.failure(DouyinPlaybackPageError.invalidVideoID))
            return
        }
        var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 25)
        request.setValue("no-cache", forHTTPHeaderField: "Cache-Control")
        webView.load(request)
    }

    private func finish(_ result: Result<DouyinPageInfo, Error>) {
        guard let continuation else { return }
        self.continuation = nil
        timeoutTask?.cancel()
        timeoutTask = nil
        webView?.stopLoading()
        webView?.navigationDelegate = nil
        webView?.configuration.userContentController.removeScriptMessageHandler(forName: Self.handlerName)
        webView?.removeFromSuperview()
        webView = nil
        continuation.resume(with: result)
    }

    private static func captureScript(videoID: String, handlerName: String) -> String {
        // The page itself makes the anonymous playback request and generates any
        // request metadata it needs. This bridge only copies public format fields;
        // it never reads cookies, storage, or authentication headers.
        """
        (() => {
          const expectedID = "\(videoID)";
          const handler = window.webkit?.messageHandlers?.\(handlerName);
          if (!handler) return;

          const report = (payload) => {
            const aweme = payload?.aweme_detail || payload?.data?.aweme_detail;
            if (!aweme || String(aweme.aweme_id || aweme.awemeID || "") !== expectedID || !aweme.video) return;
            const baseWidth = Number(aweme.video.width || 0);
            const baseHeight = Number(aweme.video.height || 0);
            const formats = (aweme.video.bit_rate || []).map((item) => {
              const address = item.play_addr || {};
              const urls = Array.isArray(address.url_list) ? address.url_list : [];
              const url = urls.find((candidate) => typeof candidate === "string" && candidate.startsWith("https://"));
              return {
                gearName: String(item.gear_name || ""),
                width: Number(address.width || item.width || baseWidth),
                height: Number(address.height || item.height || baseHeight),
                bitrate: Number(item.bit_rate || 0),
                sizeBytes: Number(address.data_size || address.size || 0),
                codec: String(item.codec_type || ""),
                url: url || null
              };
            }).filter((item) => item.url && item.width > 0 && item.height > 0 && item.bitrate > 0);
            if (formats.length === 0) return;
            handler.postMessage({
              awemeID: expectedID,
              title: String(aweme.desc || "抖音视频").slice(0, 200),
              duration: Number(aweme.video.duration || 0),
              formats
            });
          };

          const detailPath = "/aweme/v1/web/aweme/detail/";
          if (typeof window.fetch === "function") {
            const originalFetch = window.fetch;
            window.fetch = function(...args) {
              const requestURL = typeof args[0] === "string" ? args[0] : String(args[0]?.url || "");
              const responsePromise = originalFetch.apply(this, args);
              if (requestURL.includes(detailPath)) {
                responsePromise.then((response) => response.clone().json().then(report).catch(() => {})).catch(() => {});
              }
              return responsePromise;
            };
          }

          const originalOpen = XMLHttpRequest.prototype.open;
          const originalSend = XMLHttpRequest.prototype.send;
          XMLHttpRequest.prototype.open = function(method, url, ...args) {
            this.__localToolboxDouyinDetail = String(url || "").includes(detailPath);
            return originalOpen.call(this, method, url, ...args);
          };
          XMLHttpRequest.prototype.send = function(...args) {
            if (this.__localToolboxDouyinDetail) {
              this.addEventListener("load", () => {
                try { report(JSON.parse(this.responseText)); } catch (_) {}
              }, { once: true });
            }
            return originalSend.apply(this, args);
          };
        })();
        """
    }
}

extension DouyinPlaybackPageExtractor: WKNavigationDelegate {
    func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationAction: WKNavigationAction,
        decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void
    ) {
        guard let url = navigationAction.request.url else {
            decisionHandler(.cancel)
            finish(.failure(DouyinPlaybackPageError.blockedNavigation("缺少 URL")))
            return
        }
        if url.scheme?.lowercased() == "about" {
            decisionHandler(.allow)
            return
        }
        guard url.scheme?.lowercased() == "https" else {
            decisionHandler(.cancel)
            finish(.failure(DouyinPlaybackPageError.blockedNavigation("协议 \(url.scheme ?? "未知")")))
            return
        }
        guard url.user == nil, url.password == nil else {
            decisionHandler(.cancel)
            finish(.failure(DouyinPlaybackPageError.blockedNavigation("URL 含用户凭据")))
            return
        }
        guard let targetFrame = navigationAction.targetFrame else {
            decisionHandler(.cancel)
            return
        }
        if !targetFrame.isMainFrame {
            decisionHandler(.allow)
            return
        }
        guard VideoPlatform.match(url: url) == .douyin else {
            decisionHandler(.cancel)
            finish(.failure(DouyinPlaybackPageError.blockedNavigation("主框架主机 \(url.host ?? "未知")")))
            return
        }
        decisionHandler(.allow)
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        guard (error as? URLError)?.code != .cancelled else { return }
        let failure = error as NSError
        finish(.failure(DouyinPlaybackPageError.pageFailed(domain: failure.domain, code: failure.code)))
    }
}
