import 'dart:io';
import 'package:flutter/material.dart';
import 'package:path_provider/path_provider.dart';
import 'package:share_plus/share_plus.dart';
import '../api/toolbox.dart';

class Toolbox extends StatefulWidget {
  final bool zh;
  const Toolbox({super.key, required this.zh});
  @override
  State<Toolbox> createState() => _ToolboxState();
}

class _ToolboxState extends State<Toolbox> {
  final input = TextEditingController();
  Map<Uri, VideoSource> links = {};
  String message = '';
  MediaTransfer? active;
  File? saved;
  String t(String zh, String en) => widget.zh ? zh : en;
  @override
  void dispose() {
    active?.cancel();
    input.dispose();
    super.dispose();
  }

  void identify() {
    setState(() {
      links = {};
      try {
        links = parseShares(input.text);
      } on FormatException {
        message = t('最多 30 条链接，输入不超过 65536 字符。',
            'Limit: 30 links and 65536 characters.');
        return;
      }
      message = links.isEmpty
          ? t('未识别到支持的 HTTPS 链接。', 'No supported HTTPS links found.')
          : '';
    });
  }

  Future<void> save(Uri link) async {
    if (active != null) return;
    final job = MediaTransfer();
    setState(() {
      active = job;
      message = t('正在识别画质…', 'Loading formats…');
    });
    try {
      final formats = await job.resolve(link);
      if (!mounted || active != job) return;
      if (formats.isEmpty) throw const FormatException();
      final codec = await showDialog<String>(
          context: context,
          builder: (ctx) =>
              SimpleDialog(title: Text(t('选择画质', 'Choose format')), children: [
                for (final key in formats.keys)
                  SimpleDialogOption(
                      onPressed: () => Navigator.pop(ctx, key),
                      child: Text(key.toUpperCase()))
              ]));
      if (!mounted || active != job) return;
      if (codec == null) {
        message = '';
        return;
      }
      final refreshed = await job.resolve(link);
      var last = -1;
      final file = await job.download(
          refreshed[codec]!, await getApplicationDocumentsDirectory(), (bytes) {
        if (mounted && active == job && bytes ~/ 1048576 != last) {
          last = bytes ~/ 1048576;
          setState(() => message = t('下载中', 'Downloading') + ' · $last MB');
        }
      });
      if (mounted && active == job) {
        saved = file;
        message = t('已保存', 'Saved') + ' · ${file.path}';
      }
    } catch (_) {
      if (mounted && active == job)
        message = t('已停止。请检查网络和视频分享链接，遇到登录或验证请使用原应用。',
            'Stopped. Check the network and share link. Use the original app if sign-in is required.');
    } finally {
      job.cancel();
      if (mounted && active == job) setState(() => active = null);
    }
  }

  Future<void> export() async {
    try {
      final md = transcriptMarkdown(input.text, widget.zh);
      final root = await getApplicationDocumentsDirectory();
      final folder = await root.createTemp('Bench-');
      final file = await File('${folder.path}/transcript.md')
          .writeAsString(md, flush: true);
      if (mounted)
        setState(() {
          saved = file;
          message = t('已保存', 'Saved') + ' · ${file.path}';
        });
    } catch (_) {
      if (mounted)
        setState(() => message =
            t('请粘贴正文或有效的 Whisper JSON。', 'Paste text or valid Whisper JSON.'));
    }
  }

  @override
  Widget build(BuildContext context) => Scaffold(
      appBar: AppBar(title: Text(t('影音工具', 'Media tools'))),
      body: Center(
          child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 760),
              child: ListView(padding: const EdgeInsets.all(20), children: [
                Text(t('视频链接', 'Video links'),
                    style: Theme.of(context).textTheme.headlineSmall),
                const SizedBox(height: 8),
                Text(t('只保存有权下载的内容。抖音和 B 站仅支持公开页直接提供的完整视频，不支持分离音轨、登录或付费内容。',
                    'Authorized media only. Douyin and Bilibili require a complete public video. No separate streams or sign-in.')),
                const SizedBox(height: 16),
                TextField(
                    controller: input,
                    enabled: active == null,
                    minLines: 4,
                    maxLines: 8,
                    onChanged: (_) => setState(() {
                          links = {};
                          message = '';
                        }),
                    decoration: InputDecoration(
                        border: const OutlineInputBorder(),
                        hintText: t('粘贴分享文案、文稿或 Whisper JSON',
                            'Paste links, text or Whisper JSON'))),
                const SizedBox(height: 12),
                Wrap(spacing: 10, runSpacing: 8, children: [
                  FilledButton(
                      onPressed: active == null ? identify : null,
                      child: Text(t('识别链接', 'Find links'))),
                  OutlinedButton(
                      onPressed: active == null ? export : null,
                      child:
                          Text(t('文稿导出 Markdown', 'Export text to Markdown'))),
                  if (active != null)
                    TextButton(
                        onPressed: () {
                          active?.cancel();
                          setState(() {
                            active = null;
                            message = t('已取消', 'Cancelled');
                          });
                        },
                        child: Text(t('取消', 'Cancel'))),
                ]),
                if (message.isNotEmpty)
                  Padding(
                      padding: const EdgeInsets.symmetric(vertical: 16),
                      child: SelectableText(message)),
                if (saved != null)
                  Builder(
                      builder: (ctx) => ListTile(
                          title: Text(saved!.uri.pathSegments.last),
                          trailing: const Icon(Icons.ios_share),
                          onTap: () async {
                            final box = ctx.findRenderObject() as RenderBox;
                            try {
                              await SharePlus.instance.share(ShareParams(
                                  files: [XFile(saved!.path)],
                                  sharePositionOrigin:
                                      box.localToGlobal(Offset.zero) &
                                          box.size));
                            } catch (_) {
                              if (mounted)
                                setState(() => message = saved!.path);
                            }
                          })),
                for (final entry in links.entries)
                  Card(
                      child: ListTile(
                          title: Text([
                            t('抖音', 'Douyin'),
                            t('B 站', 'Bilibili'),
                            t('视频号', 'Channels')
                          ][entry.value.index]),
                          subtitle: Text(entry.key.host),
                          trailing: IconButton(
                              tooltip: t('下载', 'Download'),
                              onPressed:
                                  active == null ? () => save(entry.key) : null,
                              icon: const Icon(Icons.download)))),
              ]))));
}
