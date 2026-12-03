import 'package:flutter/material.dart';

import '../l10n/app_localizations.dart';

typedef OrderedSortKey<F> = ({F field, bool descending});

class OrderedSortEditor<F extends Enum> extends StatefulWidget {
  const OrderedSortEditor({
    super.key,
    required this.title,
    required this.fields,
    required this.initial,
    required this.label,
    required this.save,
    this.defaultDescending,
  });
  final String title;
  final List<F> fields;
  final List<OrderedSortKey<F>> initial;
  final String Function(F) label;
  final bool Function(F)? defaultDescending;
  final Future<bool> Function(List<OrderedSortKey<F>>) save;

  @override
  State<OrderedSortEditor<F>> createState() => _OrderedSortEditorState<F>();
}

class _OrderedSortEditorState<F extends Enum>
    extends State<OrderedSortEditor<F>> {
  late final draft = [...widget.initial];
  bool busy = false;
  bool failed = false;

  Future<void> _apply() async {
    setState(() {
      busy = true;
      failed = false;
    });
    final success = await widget.save(List.unmodifiable(draft));
    if (!mounted) return;
    if (success) {
      Navigator.of(context).pop();
      return;
    }
    setState(() {
      busy = false;
      failed = true;
    });
  }

  @override
  Widget build(BuildContext context) {
    final available = widget.fields.where(
      (field) => !draft.any((key) => key.field == field),
    );
    return SafeArea(
      child: SingleChildScrollView(
        padding: const EdgeInsets.all(12),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(widget.title, style: Theme.of(context).textTheme.titleMedium),
            for (final (index, key) in draft.indexed)
              Row(
                children: [
                  Expanded(
                    child: Text('${index + 1}. ${widget.label(key.field)}'),
                  ),
                  IconButton(
                    tooltip: context.tr('정렬 방향 바꾸기'),
                    onPressed: busy
                        ? null
                        : () => setState(
                            () => draft[index] = (
                              field: key.field,
                              descending: !key.descending,
                            ),
                          ),
                    icon: Icon(key.descending ? Icons.south : Icons.north),
                  ),
                  IconButton(
                    tooltip: context.tr('위로 이동'),
                    onPressed: busy || index == 0
                        ? null
                        : () => setState(
                            () =>
                                draft.insert(index - 1, draft.removeAt(index)),
                          ),
                    icon: const Icon(Icons.keyboard_arrow_up),
                  ),
                  IconButton(
                    tooltip: context.tr('정렬 기준 삭제'),
                    onPressed: busy
                        ? null
                        : () => setState(() => draft.removeAt(index)),
                    icon: const Icon(Icons.close),
                  ),
                ],
              ),
            if (available.isNotEmpty)
              DropdownButtonFormField<F>(
                key: ValueKey(draft.length),
                isExpanded: true,
                decoration: InputDecoration(labelText: context.tr('정렬 기준 추가')),
                items: [
                  for (final field in available)
                    DropdownMenuItem(
                      value: field,
                      child: Text(widget.label(field)),
                    ),
                ],
                onChanged: busy
                    ? null
                    : (field) {
                        if (field != null) {
                          setState(
                            () => draft.add((
                              field: field,
                              descending:
                                  widget.defaultDescending?.call(field) ??
                                  false,
                            )),
                          );
                        }
                      },
              ),
            if (failed)
              Text(
                context.tr('정렬 설정을 저장하지 못했습니다.'),
                style: TextStyle(color: Theme.of(context).colorScheme.error),
              ),
            Wrap(
              alignment: WrapAlignment.end,
              children: [
                TextButton(
                  onPressed: busy ? null : () => setState(draft.clear),
                  child: Text(context.tr('기본 순서')),
                ),
                TextButton(
                  onPressed: busy ? null : () => Navigator.of(context).pop(),
                  child: Text(context.tr('취소')),
                ),
                FilledButton(
                  onPressed: busy ? null : _apply,
                  child: Text(context.tr('적용')),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
