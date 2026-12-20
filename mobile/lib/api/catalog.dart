import 'dart:convert';
import 'dart:io';
import 'package:flutter/services.dart';
import 'package:path_provider/path_provider.dart';

class Plugin {
  final String id, zh, en, version, capability;
  const Plugin(this.id, this.zh, this.en, this.version, this.capability);
  static const allowed = {
    'media.download',
    'media.transcribe',
    'photos.review'
  };
  static List<Plugin> parse(String text) {
    final entries = jsonDecode(text) as List;
    if (entries.length > 256) throw const FormatException();
    final seen = <String>{};
    final result = <Plugin>[];
    for (final row in entries) {
      final item = Plugin(
          row['id'],
          row['display']['zh'] ?? row['display']['en'],
          row['display']['en'],
          row['version'],
          row['capability']);
      if (!RegExp(r'^[a-z][a-z0-9-]{0,63}$').hasMatch(item.id) ||
          !seen.add(item.id) ||
          !RegExp(r'^\d{1,8}\.\d{1,8}\.\d{1,8}$').hasMatch(item.version) ||
          item.zh.length > 80 ||
          item.en.length > 80) throw const FormatException();
      if (allowed.contains(item.capability)) result.add(item);
    }
    return result;
  }
}

class Catalog {
  Future<File> get file async =>
      File('${(await getApplicationSupportDirectory()).path}/catalog-v1.json');
  Future<List<Plugin>> local() async {
    try {
      return Plugin.parse(await (await file).readAsString());
    } catch (_) {
      return Plugin.parse(await rootBundle.loadString('assets/catalog.json'));
    }
  }

  Future<List<Plugin>> refresh() async {
    final client = HttpClient()..connectionTimeout = const Duration(seconds: 8);
    try {
      final request = await client.getUrl(Uri.https('raw.githubusercontent.com',
          '/kindred-plugin-market/plugin-market/main/mobile.json'));
      request.followRedirects = false;
      final response =
          await request.close().timeout(const Duration(seconds: 8));
      if (response.statusCode != 200) throw const FormatException();
      final bytes = <int>[];
      await for (final chunk in response.timeout(const Duration(seconds: 8))) {
        if (bytes.length + chunk.length > 262144) throw const FormatException();
        bytes.addAll(chunk);
      }
      final result = Plugin.parse(utf8.decode(bytes));
      final target = await file;
      final tmp = File('${target.path}.tmp');
      await tmp.writeAsBytes(bytes, flush: true);
      await tmp.rename(target.path);
      return result;
    } finally {
      client.close(force: true);
    }
  }
}
