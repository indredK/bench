import 'package:flutter/material.dart';
import 'api/catalog.dart';
import 'screens/toolbox.dart';
import 'screens/local.dart';

void main() => runApp(const Bench());

class Bench extends StatelessWidget {
  const Bench({super.key});
  @override
  Widget build(BuildContext context) => MaterialApp(
      title: 'Bench',
      debugShowCheckedModeBanner: false,
      theme: ThemeData(colorSchemeSeed: const Color(0xff146554)),
      darkTheme: ThemeData(
          colorSchemeSeed: const Color(0xff146554),
          brightness: Brightness.dark),
      home: const Market());
}

class Market extends StatefulWidget {
  const Market({super.key, this.catalog});
  final Catalog? catalog;
  @override
  State<Market> createState() => _MarketState();
}

class _MarketState extends State<Market> {
  late final store = widget.catalog ?? Catalog();
  List<Plugin> entries = [];
  bool zh = true, refreshing = false, offline = false;
  @override
  void initState() {
    super.initState();
    load();
  }

  Future<void> load() async {
    if (refreshing) return;
    setState(() => refreshing = true);
    try {
      final initial = await store.local();
      if (!mounted) return;
      setState(() => entries = initial);
      final remote = await store.refresh();
      if (mounted)
        setState(() {
          entries = remote;
          offline = false;
        });
    } catch (_) {
      if (mounted) setState(() => offline = true);
    } finally {
      if (mounted) setState(() => refreshing = false);
    }
  }

  @override
  Widget build(BuildContext context) => Scaffold(
      appBar: AppBar(title: const Text('Bench'), actions: [
        TextButton(
            onPressed: () => setState(() => zh = !zh),
            child: Text(zh ? 'EN' : '中文')),
        IconButton(
            onPressed: refreshing ? null : load,
            tooltip: zh ? '刷新市场' : 'Refresh',
            icon: const Icon(Icons.refresh))
      ]),
      body: SafeArea(
          child: Center(
              child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 720),
                  child: ListView(padding: const EdgeInsets.all(20), children: [
                    Text(zh ? '插件市场' : 'Plugins',
                        style: Theme.of(context).textTheme.headlineMedium),
                    const SizedBox(height: 12),
                    if (refreshing) const LinearProgressIndicator(),
                    Text(offline
                        ? (zh ? '正在使用本地目录' : 'Using local catalog')
                        : (zh ? '本机可用' : 'Available on device')),
                    const SizedBox(height: 12),
                    if (entries.isEmpty && !refreshing)
                      Text(zh
                          ? '当前目录没有适用于本机的插件'
                          : 'No compatible plugins in this catalog'),
                    for (final item in entries)
                      Card(
                          child: ListTile(
                        contentPadding: const EdgeInsets.symmetric(
                            horizontal: 18, vertical: 10),
                        leading: Icon(switch (item.capability) {
                          'media.download' => Icons.video_library_outlined,
                          'media.transcribe' => Icons.graphic_eq,
                          _ => Icons.photo_library_outlined
                        }),
                        title: Text(zh ? item.zh : item.en),
                        subtitle: Text('v${item.version}'),
                        trailing: const Icon(Icons.chevron_right),
                        onTap: () => Navigator.push(
                            context,
                            MaterialPageRoute(
                                builder: (_) => item.capability ==
                                        'media.download'
                                    ? Toolbox(zh: zh)
                                    : LocalTool(
                                        photos:
                                            item.capability == 'photos.review',
                                        zh: zh,
                                        title: zh ? item.zh : item.en))),
                      ))
                  ])))));
}
