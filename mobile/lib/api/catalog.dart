import 'dart:convert';
import 'package:flutter/services.dart';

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
  Future<List<Plugin>> local() async =>
      Plugin.parse(await rootBundle.loadString('assets/catalog.json'));
}
