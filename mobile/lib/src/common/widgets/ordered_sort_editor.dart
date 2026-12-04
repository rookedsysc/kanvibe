import 'package:flutter/material.dart';

import '../constants/app_colors.dart';
import '../l10n/app_localizations.dart';

typedef OrderedSortKey<F> = ({F field, bool descending});

Future<void> showOrderedSortDialog(
  BuildContext context,
  WidgetBuilder builder,
) {
  return showDialog<void>(
    context: context,
    barrierColor: const Color(0xAA090A0C),
    builder: (context) {
      final width = MediaQuery.sizeOf(context).width;
      return Dialog(
        insetPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 16),
        constraints: BoxConstraints(maxWidth: width < 600 ? 356 : 470),
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(11),
          side: BorderSide(color: context.colors.borderStrong),
        ),
        backgroundColor: Theme.of(context).brightness == Brightness.dark
            ? const Color(0xFF1B1C20)
            : context.colors.bgSurface,
        clipBehavior: Clip.antiAlias,
        child: Padding(
          padding: const EdgeInsets.all(1),
          child: builder(context),
        ),
      );
    },
  );
}

class OrderedSortEditor<F extends Enum> extends StatefulWidget {
  const OrderedSortEditor({
    super.key,
    required this.title,
    required this.defaultHint,
    required this.fields,
    required this.initial,
    required this.label,
    required this.directionLabel,
    required this.save,
    this.defaultDescending,
  });
  final String title;
  final String defaultHint;
  final List<F> fields;
  final List<OrderedSortKey<F>> initial;
  final String Function(F) label;
  final String Function(F, bool) directionLabel;
  final bool Function(F)? defaultDescending;
  final Future<bool> Function(List<OrderedSortKey<F>>) save;

  @override
  State<OrderedSortEditor<F>> createState() => _OrderedSortEditorState<F>();
}

class _OrderedSortEditorState<F extends Enum>
    extends State<OrderedSortEditor<F>> {
  late final draft = [...widget.initial];
  final directionFocus = <F, FocusNode>{};
  final addFocus = FocusNode();
  bool busy = false;
  bool failed = false;

  @override
  void dispose() {
    addFocus.dispose();
    for (final node in directionFocus.values) {
      node.dispose();
    }
    super.dispose();
  }

  void _focusAfterLayout(F? field) {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      (directionFocus[field] ?? addFocus).requestFocus();
    });
  }

  void _move(int index, int to) {
    final key = draft[index];
    setState(() => draft.insert(to, draft.removeAt(index)));
    _focusAfterLayout(key.field);
  }

  Future<void> _apply() async {
    setState(() {
      busy = true;
      failed = false;
    });
    final success = await widget.save(List.unmodifiable(draft));
    if (!mounted) return;
    if (success) {
      if (ModalRoute.of(context)?.isCurrent == true) {
        Navigator.of(context).pop();
      }
      return;
    }
    setState(() {
      busy = false;
      failed = true;
    });
  }

  ButtonStyle _buttonStyle({double height = 44, double padding = 10}) =>
      OutlinedButton.styleFrom(
        foregroundColor: context.colors.textPrimary,
        minimumSize: Size(height == 44 ? 46 : 0, height),
        padding: EdgeInsets.symmetric(horizontal: padding),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
        side: BorderSide(color: context.colors.borderStrong),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(5)),
        textStyle: const TextStyle(fontSize: 13, letterSpacing: 0),
      );

  Widget _menu<T>({
    required String label,
    required String description,
    required FocusNode focus,
    required Map<T, String> choices,
    required ValueChanged<T> onSelect,
    T? selected,
  }) => MenuAnchor(
    childFocusNode: focus,
    menuChildren: [
      for (final option in choices.entries)
        MenuItemButton(
          onPressed: () => onSelect(option.key),
          trailingIcon: selected == option.key
              ? const Icon(Icons.check, size: 14)
              : null,
          child: Text(option.value),
        ),
    ],
    builder: (context, menu, _) => Tooltip(
      message: description,
      child: OutlinedButton(
        focusNode: focus,
        onPressed: busy ? null : () => menu.isOpen ? menu.close() : menu.open(),
        style: _buttonStyle(height: 42).copyWith(
          backgroundColor: WidgetStatePropertyAll(
            Theme.of(context).brightness == Brightness.dark
                ? const Color(0xFF151619)
                : context.colors.bgPage,
          ),
          side: WidgetStateProperty.resolveWith(
            (states) => BorderSide(
              width: states.contains(WidgetState.focused) ? 2 : 1,
              color: states.contains(WidgetState.focused)
                  ? Theme.of(context).colorScheme.primary
                  : context.colors.borderStrong,
            ),
          ),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 7,
          children: [
            Text(label),
            const Icon(Icons.keyboard_arrow_down, size: 14),
          ],
        ),
      ),
    ),
  );

  Widget _row(int index, OrderedSortKey<F> key, bool stacked) {
    final field = key.field;
    final name = widget.label(field);
    final direction = _menu<bool>(
      label: widget.directionLabel(field, key.descending),
      description: context.tr('{name} 정렬 방향', {'name': name}),
      focus: directionFocus.putIfAbsent(field, FocusNode.new),
      choices: {
        for (final desc in [false, true])
          desc: widget.directionLabel(field, desc),
      },
      selected: key.descending,
      onSelect: (desc) =>
          setState(() => draft[index] = (field: field, descending: desc)),
    );
    Widget action(IconData icon, String tooltip, VoidCallback? press) =>
        IconButton(
          tooltip: context.tr(tooltip, {'name': name}),
          padding: EdgeInsets.zero,
          constraints: const BoxConstraints(minWidth: 28, minHeight: 42),
          style: IconButton.styleFrom(
            tapTargetSize: MaterialTapTargetSize.shrinkWrap,
          ),
          iconSize: 14,
          onPressed: busy ? null : press,
          icon: Icon(icon),
        );
    final controls = Wrap(
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        direction,
        const SizedBox(width: 3),
        action(
          Icons.arrow_upward,
          '{name} 순서 올리기',
          index == 0 ? null : () => _move(index, index - 1),
        ),
        action(
          Icons.arrow_downward,
          '{name} 순서 내리기',
          index == draft.length - 1 ? null : () => _move(index, index + 1),
        ),
        action(Icons.close, '{name} 기준 삭제', () {
          setState(() => draft.removeAt(index));
          _focusAfterLayout(null);
        }),
      ],
    );
    final title = Row(
      children: [
        SizedBox(
          width: 12,
          child: Text(
            '${index + 1}',
            textAlign: TextAlign.center,
            style: TextStyle(color: context.colors.textSecondary),
          ),
        ),
        const SizedBox(width: 3),
        Expanded(
          child: Text(
            name,
            style: const TextStyle(fontWeight: FontWeight.w600),
          ),
        ),
      ],
    );
    return Container(
      key: ValueKey('sort-rule-${field.name}'),
      padding: const EdgeInsets.symmetric(vertical: 7),
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: context.colors.borderStrong)),
      ),
      child: stacked
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 4,
              children: [title, controls],
            )
          : Row(
              children: [
                Expanded(child: title),
                controls,
              ],
            ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final available = {
      for (final field in widget.fields)
        if (!draft.any((key) => key.field == field)) field: widget.label(field),
    };
    final stacked =
        MediaQuery.sizeOf(context).width < 335 ||
        MediaQuery.textScalerOf(context).scale(13) > 17;
    final cancel = busy ? null : () => Navigator.of(context).pop();
    return PopScope(
      canPop: !busy,
      child: SingleChildScrollView(
        child: DefaultTextStyle.merge(
          style: TextStyle(
            fontSize: 13,
            height: 1.5,
            letterSpacing: 0,
            color: context.colors.textPrimary,
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Container(
                constraints: const BoxConstraints(minHeight: 70),
                padding: const EdgeInsets.symmetric(horizontal: 17),
                decoration: BoxDecoration(
                  border: Border(
                    bottom: BorderSide(color: context.colors.borderDefault),
                  ),
                ),
                child: Row(
                  children: [
                    Expanded(
                      child: Text(
                        widget.title,
                        style: const TextStyle(
                          fontSize: 16,
                          fontWeight: FontWeight.w700,
                        ),
                      ),
                    ),
                    IconButton(
                      tooltip: context.tr('닫기'),
                      onPressed: cancel,
                      icon: const Icon(Icons.close, size: 18),
                    ),
                  ],
                ),
              ),
              Padding(
                padding: const EdgeInsets.all(18),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Text(
                      draft.isEmpty
                          ? widget.defaultHint
                          : context.tr('위에서부터 적용하며, 값이 같으면 다음 기준으로 정렬합니다.'),
                      style: TextStyle(color: context.colors.textSecondary),
                    ),
                    const SizedBox(height: 10),
                    for (final (index, key) in draft.indexed)
                      _row(index, key, stacked),
                    const SizedBox(height: 10),
                    Wrap(
                      alignment: WrapAlignment.spaceBetween,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      spacing: 8,
                      children: [
                        if (available.isNotEmpty)
                          _menu<F>(
                            label: context.tr('＋ 기준 추가'),
                            description: context.tr('정렬 기준 추가'),
                            focus: addFocus,
                            choices: available,
                            onSelect: (field) {
                              setState(
                                () => draft.add((
                                  field: field,
                                  descending:
                                      widget.defaultDescending?.call(field) ??
                                      false,
                                )),
                              );
                              _focusAfterLayout(field);
                            },
                          ),
                        if (draft.isNotEmpty)
                          TextButton(
                            style: _buttonStyle(height: 42, padding: 8)
                                .copyWith(
                                  side: const WidgetStatePropertyAll(
                                    BorderSide.none,
                                  ),
                                  foregroundColor: WidgetStatePropertyAll(
                                    context.colors.textSecondary,
                                  ),
                                ),
                            onPressed: busy
                                ? null
                                : () {
                                    setState(draft.clear);
                                    _focusAfterLayout(null);
                                  },
                            child: Text(context.tr('기본 순서로')),
                          ),
                      ],
                    ),
                    if (failed)
                      Text(
                        context.tr('정렬 설정을 저장하지 못했습니다.'),
                        style: TextStyle(
                          color: Theme.of(context).colorScheme.error,
                        ),
                      ),
                    const SizedBox(height: 14),
                    Wrap(
                      alignment: WrapAlignment.end,
                      spacing: 7,
                      children: [
                        OutlinedButton(
                          onPressed: cancel,
                          style: _buttonStyle(),
                          child: Text(context.tr('취소')),
                        ),
                        FilledButton(
                          onPressed: busy ? null : _apply,
                          style: _buttonStyle().copyWith(
                            foregroundColor: const WidgetStatePropertyAll(
                              Colors.white,
                            ),
                            side: const WidgetStatePropertyAll(BorderSide.none),
                          ),
                          child: Text(context.tr('적용')),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
