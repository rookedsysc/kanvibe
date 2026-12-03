import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/constants/app_colors.dart';
import '../../../../common/constants/app_theme.dart';
import '../../../../common/l10n/app_localizations.dart';
import '../../application/diff_controller.dart';
import '../../domain/git_diff.dart';
import '../diff_file_screen.dart';

/// The dock owns the toolbar, so the changed file list and its preview share one surface.
class TaskDiffPreview extends ConsumerStatefulWidget {
  const TaskDiffPreview({required this.taskId, required this.files, super.key});

  final String taskId;
  final List<ChangedFile> files;

  @override
  ConsumerState<TaskDiffPreview> createState() => _TaskDiffPreviewState();
}

class _TaskDiffPreviewState extends ConsumerState<TaskDiffPreview> {
  String? _selectedPath;
  final _viewed = <String>{};

  @override
  Widget build(BuildContext context) {
    final active =
        widget.files.where((file) => file.path == _selectedPath).firstOrNull ??
        widget.files.first;
    final provider = diffDocumentProvider((
      taskId: widget.taskId,
      filePath: active.path,
    ));
    return ListView(
      padding: const EdgeInsets.fromLTRB(12, 14, 12, 24),
      children: [
        Card(
          elevation: 0,
          margin: EdgeInsets.zero,
          clipBehavior: Clip.antiAlias,
          color: context.colors.bgSurface,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(8),
            side: BorderSide(color: context.colors.borderDefault),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Padding(
                padding: const EdgeInsets.only(left: 12),
                child: Row(
                  children: [
                    Expanded(
                      child: Text(
                        context.tr('작업 변경 파일 {count}개', {
                          'count': widget.files.length,
                        }),
                        style: Theme.of(context).textTheme.labelLarge,
                      ),
                    ),
                    IconButton(
                      tooltip: context.tr('새로고침'),
                      icon: const Icon(Icons.refresh, size: 16),
                      onPressed: () {
                        ref.invalidate(diffFilesProvider(widget.taskId));
                        ref.invalidate(provider);
                      },
                    ),
                  ],
                ),
              ),
              for (final file in widget.files)
                Material(
                  color: active.path == file.path
                      ? context.colors.buttonNeutral
                      : Colors.transparent,
                  child: ListTile(
                    key: ValueKey('diff-file-${file.path}'),
                    dense: true,
                    minTileHeight: 44,
                    contentPadding: const EdgeInsets.symmetric(horizontal: 10),
                    minLeadingWidth: 14,
                    horizontalTitleGap: 8,
                    leading: Icon(
                      Icons.insert_drive_file_outlined,
                      size: 15,
                      color: context.colors.textSecondary,
                    ),
                    title: Text(
                      file.path,
                      style: monoStyle(
                        fontSize: 12,
                        color: context.colors.textPrimary,
                      ),
                    ),
                    subtitle: file.originalPath == null
                        ? null
                        : Text('${file.originalPath} → ${file.path}'),
                    trailing: Text(
                      file.statusLetter,
                      style: monoStyle(
                        fontSize: 11,
                        color: context.colors.textMuted,
                      ),
                    ),
                    selected: active.path == file.path,
                    onTap: () => setState(() => _selectedPath = file.path),
                  ),
                ),
              const Divider(height: 1),
              Padding(
                padding: const EdgeInsets.fromLTRB(10, 4, 4, 4),
                child: Row(
                  children: [
                    Expanded(
                      child: Text(
                        active.path,
                        style: monoStyle(
                          fontSize: 11,
                          color: context.colors.textPrimary,
                        ),
                      ),
                    ),
                    Text(
                      '+${active.additions} −${active.deletions}',
                      style: monoStyle(
                        fontSize: 11,
                        color: context.colors.textSecondary,
                      ),
                    ),
                    Checkbox(
                      semanticLabel: context.tr('파일 검토 완료'),
                      value: _viewed.contains(active.path),
                      onChanged: (checked) => setState(() {
                        if (checked == true) {
                          _viewed.add(active.path);
                        } else {
                          _viewed.remove(active.path);
                        }
                      }),
                    ),
                    IconButton(
                      tooltip: context.tr('변경 검토'),
                      icon: const Icon(Icons.open_in_new, size: 16),
                      onPressed: () => Navigator.of(context).push(
                        MaterialPageRoute<void>(
                          builder: (_) => DiffFileScreen(
                            taskId: widget.taskId,
                            file: active,
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
              const Divider(height: 1),
              ref
                  .watch(provider)
                  .when(
                    loading: () => const LinearProgressIndicator(),
                    error: (_, _) => TextButton(
                      onPressed: () => ref.invalidate(provider),
                      child: Text(context.tr('다시 시도')),
                    ),
                    data: (document) => _PatchExcerpt(document: document),
                  ),
            ],
          ),
        ),
      ],
    );
  }
}

/// Show the changed range with one context line on either side. The full files
/// remain available in the comparison editor even when the preview is clipped.
class _PatchExcerpt extends StatelessWidget {
  const _PatchExcerpt({required this.document});
  final DiffFileContents document;
  @override
  Widget build(BuildContext context) {
    final before = document.original.isEmpty
        ? <String>[]
        : document.original.split('\n');
    final after = document.content.isEmpty
        ? <String>[]
        : document.content.split('\n');
    var start = 0;
    while (start < before.length &&
        start < after.length &&
        before[start] == after[start]) {
      start++;
    }
    var oldEnd = before.length, newEnd = after.length;
    while (oldEnd > start &&
        newEnd > start &&
        before[oldEnd - 1] == after[newEnd - 1]) {
      oldEnd--;
      newEnd--;
    }
    Widget line(int number, String sign, String content, Color color) =>
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 2),
          child: Text(
            '${number.toString().padLeft(3)}  $sign  $content',
            style: monoStyle(fontSize: 11, color: color),
          ),
        );
    final normal = context.colors.textPrimary;
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      padding: const EdgeInsets.symmetric(vertical: 10, horizontal: 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (start > 0) line(start, ' ', before[start - 1], normal),
          for (var i = start; i < oldEnd && i < start + 6; i++)
            line(i + 1, '−', before[i], AppColors.statusError),
          if (oldEnd > start + 6) Text('…', style: monoStyle(color: normal)),
          for (var i = start; i < newEnd && i < start + 6; i++)
            line(i + 1, '+', after[i], AppColors.statusDone),
          if (newEnd > start + 6) Text('…', style: monoStyle(color: normal)),
          if (newEnd < after.length)
            line(newEnd + 1, ' ', after[newEnd], normal),
        ],
      ),
    );
  }
}
