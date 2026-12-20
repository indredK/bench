import 'dart:convert';
import 'dart:io';

bool allowedMedia(Uri u, String provider) {
  if (u.scheme != 'https' ||
      u.port != 443 ||
      u.userInfo.isNotEmpty ||
      u.authority.contains('@')) return false;
  bool belongs(String d) => u.host == d || u.host.endsWith('.$d');
  return switch (provider) {
    'channels' => belongs('qq.com'),
    'bili' => belongs('bilivideo.com') || belongs('bilivideo.cn'),
    'douyin' => belongs('douyinvod.com') ||
        {'v5-dy-ov-experiment.zjcdn.com', 'v5-hl-zenl-ov.zjcdn.com'}
            .contains(u.host),
    _ => false
  };
}

String providerOf(Uri url) {
  if (url.scheme != 'https' ||
      url.userInfo.isNotEmpty ||
      url.port != 443 ||
      url.authority.contains('@')) throw const FormatException();
  final h = url.host;
  if (h == 'channels.weixin.qq.com') return 'channels';
  if ({'b23.tv', 'bilibili.com', 'www.bilibili.com', 'm.bilibili.com'}
      .contains(h)) return 'bili';
  if ({
    'douyin.com',
    'www.douyin.com',
    'v.douyin.com',
    'iesdouyin.com',
    'www.iesdouyin.com'
  }.contains(h)) return 'douyin';
  throw const FormatException();
}

Map<String, Uri> publicFormats(String html, String source) {
  final output = <String, Uri>{};
  void add(String? raw, String label) {
    final u = Uri.tryParse((raw ?? '').replaceAll('&amp;', '&'));
    if (u != null && allowedMedia(u, source)) output[label] = u;
  }

  for (final match in RegExp(r'''<(?:meta|video|source)\b[^>]{1,8192}>''',
          caseSensitive: false)
      .allMatches(html)) {
    final tag = match[0]!;
    if (tag.toLowerCase().startsWith('<meta') &&
        !RegExp(r'''(?:property|name)=["']og:video(?::(?:secure_)?url)?["']''',
                caseSensitive: false)
            .hasMatch(tag)) continue;
    final raw =
        RegExp(r'''\s(?:content|src)=["']([^"']+)["']''', caseSensitive: false)
            .firstMatch(tag)?[1];
    add(raw, 'MP4');
  }
  if (source == 'bili') {
    final match =
        RegExp(r'window\.__playinfo__\s*=\s*(\{[^<]+\})\s*;?\s*</script>')
            .firstMatch(html);
    if (match != null) {
      final data = jsonDecode(match[1]!);
      final parts = data['data']?['durl'];
      if (data['code'] == 0 && parts is List && parts.length == 1)
        add(parts.single['url'], 'MP4');
    }
  }
  return output;
}

Future<Map<String, Uri>> publicVideo(HttpClient client, Uri initial) async {
  final provider = providerOf(initial);
  var uri = initial;
  for (var step = 0; step < 5; step++) {
    if (providerOf(uri) != provider) throw const FormatException();
    final request = await client.getUrl(uri);
    request.followRedirects = false;
    final response = await request.close().timeout(const Duration(seconds: 15));
    if (response.isRedirect) {
      final next = response.headers.value('location');
      if (next == null) throw const FormatException();
      uri = uri.resolve(next);
      continue;
    }
    if (response.statusCode != 200 ||
        response.headers.contentType?.mimeType != 'text/html')
      throw const FormatException();
    final bytes = <int>[];
    await for (final part in response.timeout(const Duration(seconds: 15))) {
      if (bytes.length + part.length > 4194304) throw const FormatException();
      bytes.addAll(part);
    }
    return publicFormats(utf8.decode(bytes, allowMalformed: true), provider);
  }
  throw const FormatException();
}
