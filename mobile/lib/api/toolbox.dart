import 'public_video.dart';
import 'dart:convert';
import 'dart:io';

enum VideoSource { douyin, bilibili, channels }

bool _within(String host, String domain) =>
    host == domain || host.endsWith('.$domain');

bool secure(Uri u) =>
    u.scheme == 'https' &&
    u.userInfo.isEmpty &&
    u.port == 443 &&
    !u.authority.contains('@');

Map<Uri, VideoSource> parseShares(String text) {
  if (text.length > 65536) throw const FormatException();
  final result = <Uri, VideoSource>{};
  final input = text
      .replaceAll(RegExp(r'[\u200B-\u200F\uFEFF]'), '')
      .replaceAll(r'\://', '://')
      .replaceAll(r'\&', '&');
  for (final match
      in RegExp(r'''https://[^\s<>"'“”‘’]+''', caseSensitive: false)
          .allMatches(input)) {
    final u = Uri.tryParse(
        match[0]!.replaceFirst(RegExp(r'[.,!;:，。；、！？）》】)]+$'), ''));
    if (u == null || !secure(u)) continue;
    if (_within(u.host, 'douyin.com') || _within(u.host, 'iesdouyin.com')) {
      result[u] = VideoSource.douyin;
    } else if (_within(u.host, 'bilibili.com') || u.host == 'b23.tv') {
      result[u] = VideoSource.bilibili;
    } else if (u.host == 'channels.weixin.qq.com') {
      result[u] = VideoSource.channels;
    }
    if (result.length > 30) throw const FormatException();
  }
  return result;
}

String transcriptMarkdown(String raw, bool zh) {
  var content = raw.trim();
  if (content.startsWith('{')) {
    final json = jsonDecode(content) as Map;
    final rows = (json['segments'] ?? json['transcription']) as List;
    content = rows.map((row) => (row['text'] as String).trim()).join('\n\n');
  }
  if (content.trim().isEmpty) throw const FormatException();
  return (zh
          ? '# 视频文稿\n\n> 机器转写，未经校对。'
          : '# Transcript\n\n> Machine transcription, unverified.') +
      '\n\n$content\n';
}

Map<String, Uri> channelFormats(Map data) {
  final result = <String, Uri>{};
  if (data['error'] != null || (data['errCode'] ?? 0) != 0) return result;
  final feed = data['data']?['feedInfo'];
  if (feed is! Map) return result;
  for (final codec in ['h264', 'h265', 'original']) {
    if (codec == 'original' && result.isNotEmpty) break;
    final raw = codec == 'original'
        ? feed['videoUrl']
        : feed['${codec}VideoInfo']?['videoUrl'];
    if (raw is! String) continue;
    final u = Uri.tryParse(raw.replaceFirst(RegExp('^http://'), 'https://'));
    if (u != null && secure(u) && _within(u.host, 'qq.com')) result[codec] = u;
  }
  return result;
}

class MediaTransfer {
  String provider = "";
  final _client = HttpClient()..connectionTimeout = const Duration(seconds: 15);
  void cancel() => _client.close(force: true);
  Future<Map<String, Uri>> resolve(Uri link) async {
    provider = providerOf(link);
    if (provider != 'channels') return publicVideo(_client, link);
    final token = link.queryParameters['token'] ?? '';
    final eid = link.queryParameters['eid'] ?? '';
    if (!secure(link) ||
        link.host != 'channels.weixin.qq.com' ||
        token.isEmpty ||
        eid.isEmpty) throw const FormatException();
    final request = await _client.postUrl(Uri.https(
        'channels.weixin.qq.com', '/finder-preview/api/feed/get_feed_info'));
    request.followRedirects = false;
    request.headers.contentType = ContentType.json;
    request.headers.set('Origin', 'https://channels.weixin.qq.com');
    request.headers.set(
        'Referer', 'https://channels.weixin.qq.com/finder-preview/pages/feed');
    request.add(utf8.encode(jsonEncode({
      'baseReq': {'generalToken': token},
      'exportId': eid
    })));
    final response = await request.close().timeout(const Duration(seconds: 25));
    if (response.statusCode != 200) throw const FormatException();
    final bytes = <int>[];
    await for (final part in response.timeout(const Duration(seconds: 20))) {
      if (bytes.length + part.length > 2097152) throw const FormatException();
      bytes.addAll(part);
    }
    return channelFormats(jsonDecode(utf8.decode(bytes)) as Map);
  }

  Future<File> download(
      Uri uri, Directory root, void Function(int) progress) async {
    if (!allowedMedia(uri, provider)) throw const FormatException();
    final request = await _client.getUrl(uri);
    request.followRedirects = false;
    request.headers.set(
        'Referer',
        switch (provider) {
          'bili' => 'https://www.bilibili.com/',
          'douyin' => 'https://www.douyin.com/',
          _ => 'https://channels.weixin.qq.com/'
        });
    final response = await request.close().timeout(const Duration(seconds: 30));
    if (response.statusCode != 200 ||
        response.headers.value('content-range') != null)
      throw const FormatException();
    final dir = await root.createTemp('Bench-');
    final partial = File('${dir.path}/media.part');
    try {
      final target = await partial.open(mode: FileMode.writeOnly);
      var count = 0;
      final header = <int>[];
      try {
        await for (final part
            in response.timeout(const Duration(seconds: 30))) {
          if (header.length < 12) header.addAll(part.take(12 - header.length));
          count += part.length;
          if (count > 2147483648) throw const FormatException();
          await target.writeFrom(part);
          progress(count);
        }
      } finally {
        await target.close();
      }
      if (header.length < 12 ||
          ascii.decode(header.sublist(4, 8)) != 'ftyp' ||
          (response.contentLength >= 0 && response.contentLength != count))
        throw const FormatException();
      return await partial.rename('${dir.path}/video.mp4');
    } catch (_) {
      // Only the incomplete file created for this transfer is eligible for cleanup.
      if (await partial.exists()) await partial.delete();
      rethrow;
    }
  }
}
