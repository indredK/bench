import "dart:convert";
import "dart:typed_data";
import 'dart:io';
import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';
import 'package:share_plus/share_plus.dart';
import 'package:whisper_ggml/whisper_ggml.dart';
import '../api/toolbox.dart';

class LocalTool extends StatefulWidget {
  const LocalTool(
      {super.key, required this.photos, required this.zh, required this.title});
  final bool photos, zh;
  final String title;
  @override
  State<LocalTool> createState() => _LocalToolState();
}

class _LocalToolState extends State<LocalTool> {
  List<String> images = [];
  final kept = <String>{};
  int index = 0;
  bool busy = false;
  String message = '', result = '';
  String t(String z, String e) => widget.zh ? z : e;
  Future<void> work(Future<void> Function() task) async {
    if (busy) return;
    setState(() {
      busy = true;
      message = '';
    });
    try {
      await task();
    } catch (_) {
      message = t('未能完成，请检查文件、空间和模型下载网络。',
          'Check the file, storage and model network.');
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> pick() async {
    final files = await FilePicker.pickFiles(type: FileType.image);
    if (files.isEmpty) return;
    images = files.map((f) => f.path).whereType<String>().toSet().toList();
    index = 0;
    kept.clear();
  }

  Future<void> transcribe() async {
    final file = await FilePicker.pickFile(
        type: FileType.custom,
        allowedExtensions: ['wav', 'mp3', 'm4a', 'mp4', 'mov', 'aac', 'flac']);
    if (file?.path == null || !mounted) return;
    final controller = WhisperController();
    setState(() {
      message = t('准备本地模型…', 'Preparing model…');
      result = '';
    });
    await controller.downloadModel(WhisperModel.tiny);
    if (!mounted) return;
    setState(() => message = t('设备端转写中…', 'Transcribing on device…'));
    final output = await controller.transcribe(
        model: WhisperModel.tiny,
        audioPath: file!.path!,
        lang: 'auto',
        onProgress: (p) {
          if (mounted && busy)
            setState(() => message = '${t("转写中", "Transcribing")} $p%');
        });
    final text = output?.transcription.text.trim() ?? '';
    if (text.isEmpty) throw const FormatException();
    result = transcriptMarkdown(text, widget.zh);
    message = t('完成，请校对', 'Ready for review');
  }

  Future<void> share() async {
    final box = context.findRenderObject() as RenderBox;
    final files = widget.photos
        ? kept.map((p) => XFile(p)).toList()
        : [
            XFile.fromData(Uint8List.fromList(utf8.encode(result)),
                mimeType: 'text/markdown')
          ];
    await SharePlus.instance.share(ShareParams(
        files: files,
        fileNameOverrides: widget.photos ? null : ['transcript.md'],
        sharePositionOrigin: box.localToGlobal(Offset.zero) & box.size));
  }

  void decide(bool retain) {
    setState(() {
      if (retain) {
        kept.add(images[index]);
      } else {
        kept.remove(images[index]);
      }
      index++;
    });
  }

  @override
  Widget build(BuildContext context) => PopScope(
      canPop: !busy,
      child: Scaffold(
          appBar: AppBar(title: Text(widget.title)),
          body: SafeArea(
              child: ListView(padding: const EdgeInsets.all(20), children: [
            Text(widget.photos
                ? t('只查看选中的照片。跳过不会删除原图，保留的照片可统一分享。',
                    'Review selected photos. Skipping never deletes originals. Share your picks together.')
                : t('首次需联网获取 Whisper tiny 模型。文件在设备上处理，转写期间请保持页面打开。',
                    'First use downloads Whisper tiny. Files stay on this device. Keep this screen open.')),
            const SizedBox(height: 18),
            FilledButton(
                onPressed:
                    busy ? null : () => work(widget.photos ? pick : transcribe),
                child: Text(widget.photos
                    ? t('选择照片', 'Select photos')
                    : t('选择音视频并开始', 'Choose media and start'))),
            if (busy) const LinearProgressIndicator(),
            Text(message),
            if (images.isNotEmpty) ...[
              Text(
                  '${index < images.length ? index + 1 : index} / ${images.length}  ·  ${t("保留", "Kept")} ${kept.length}'),
              if (index < images.length) ...[
                Image.file(File(images[index]),
                    height: 320,
                    cacheWidth: 1000,
                    fit: BoxFit.contain,
                    errorBuilder: (_, __, ___) =>
                        const Icon(Icons.broken_image_outlined)),
                Wrap(spacing: 12, children: [
                  OutlinedButton(
                      onPressed: () => decide(false),
                      child: Text(t('跳过', 'Skip'))),
                  FilledButton(
                      onPressed: () => decide(true),
                      child: Text(t('保留', 'Keep')))
                ]),
              ],
              if (index > 0)
                TextButton(
                    onPressed: () => setState(() {
                          index--;
                          kept.remove(images[index]);
                        }),
                    child: Text(t('撤销上一步', 'Undo'))),
            ],
            if (result.isNotEmpty) SelectableText(result),
            if (result.isNotEmpty || kept.isNotEmpty)
              OutlinedButton(
                  onPressed: busy ? null : () => work(share),
                  child: Text(t('导出 / 分享', 'Export / Share'))),
          ]))));
}
