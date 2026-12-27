import 'package:bench_mobile/api/public_video.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:bench_mobile/api/catalog.dart';
import 'package:bench_mobile/api/toolbox.dart';

import 'package:bench_mobile/main.dart';
import 'package:flutter/material.dart';

class TestCatalog extends Catalog {
  TestCatalog(this.items);
  List<Plugin> items;
  @override
  Future<List<Plugin>> local() async => items;
}

void main() {
  testWidgets('offline routes and local reload without remote access',
      (tester) async {
    final store = TestCatalog(Plugin.parse(
        await rootBundle.loadString('assets/catalog.json', cache: false)));
    await tester.pumpWidget(MaterialApp(home: Market(catalog: store)));
    await tester.pumpAndSettle();
    expect(find.text('本机可用'), findsOneWidget);
    for (final route
        in {'视频下载': '识别链接', '照片筛选': '选择照片', '本地转写': '选择音视频并开始'}.entries) {
      await tester.tap(find.text(route.key));
      await tester.pumpAndSettle();
      expect(find.text(route.value), findsOneWidget);
      await tester.pageBack();
      await tester.pumpAndSettle();
    }
    store.items = [
      const Plugin('new-photo', '新照片', 'New photos', '1.0.0', 'photos.review')
    ];
    await tester.tap(find.byIcon(Icons.refresh));
    await tester.pumpAndSettle();
    expect(find.text('新照片'), findsOneWidget);
    expect(find.text('视频下载'), findsNothing);
    await tester.tap(find.text('EN'));
    await tester.pumpAndSettle();
    expect(find.text('New photos'), findsOneWidget);
    store.items = [];
    await tester.tap(find.byIcon(Icons.refresh));
    await tester.pumpAndSettle();
    expect(find.text('New photos'), findsNothing);
  });
  test('public video boundaries', () {
    expect(
        publicFormats('<video src="https://v.douyinvod.com/a.mp4">', 'douyin'),
        isNotEmpty);
    expect(
        publicFormats(
            '<video src="https://v.douyinvod.com.evil.org/a.mp4">', 'douyin'),
        isEmpty);
    expect(
        publicFormats(
            '<script>window.__playinfo__={"code":0,"data":{"durl":[{"url":"https://foo.bilivideo.com/x.mp4"}]}}</script>',
            'bili'),
        isNotEmpty);
    expect(() => providerOf(Uri.parse("https://localhost/")),
        throwsFormatException);
  });
  TestWidgetsFlutterBinding.ensureInitialized();
  test('local catalog', () async {
    final ids = Plugin.parse(await rootBundle.loadString('assets/catalog.json'))
        .map((e) => e.id);
    expect(ids,
        containsAll(['photo-triage', 'video-download', 'local-transcription']));
  });
  test('no arbitrary commands or duplicate ids', () {
    const row =
        '{"id":"demo","version":"1.0.0","display":{"en":"Demo"},"capability":"run.exe"}';
    expect(Plugin.parse('[$row]'), isEmpty);
    expect(() => Plugin.parse('[$row,$row]'), throwsFormatException);
  });
  test('links and markdown', () {
    expect(
        parseShares(
                'https://b23.tv/x https://v.douyin.com/x https://b23.tv.evil.org/')
            .length,
        2);
    expect(transcriptMarkdown('测试', true), contains('测试'));
  });
}
