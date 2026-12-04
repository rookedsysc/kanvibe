import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/l10n/app_localizations.dart';
import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../application/chat_history_controller.dart';
import '../domain/chat_history.dart';
import 'chat_transcript_rows.dart';

class ChatConversationView extends ConsumerStatefulWidget {
  const ChatConversationView({
    required this.taskId,
    required this.session,
    this.heading,
    super.key,
  });
  final String taskId;
  final ChatSession session;
  final Widget? heading;

  @override
  ConsumerState<ChatConversationView> createState() =>
      _ChatConversationViewState();
}

class _ChatConversationViewState extends ConsumerState<ChatConversationView> {
  final _scroll = ScrollController();
  bool _showLatest = false;

  @override
  void initState() {
    super.initState();
    _scroll.addListener(_onScroll);
  }

  void _onScroll() {
    final showLatest =
        _scroll.position.extentAfter > _scroll.position.viewportDimension;
    if (showLatest != _showLatest) setState(() => _showLatest = showLatest);
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final provider = chatMessagesProvider((
      taskId: widget.taskId,
      session: widget.session,
    ));
    final messages = ref.watch(provider);
    final target = (taskId: widget.taskId, session: widget.session);
    final selected = ref.watch(chatMessageRolesProvider(target));
    return Stack(
      children: [
        CustomScrollView(
          key: PageStorageKey(
            'chat-messages:${widget.taskId}:${widget.session.key}',
          ),
          controller: _scroll,
          slivers: [
            if (widget.heading != null)
              SliverToBoxAdapter(child: widget.heading),
            SliverPadding(
              padding: const EdgeInsets.fromLTRB(12, 8, 12, 7),
              sliver: SliverToBoxAdapter(
                child: _ChatMessageSearchField(
                  key: ValueKey((widget.taskId, widget.session.key)),
                  target: target,
                ),
              ),
            ),
            SliverPadding(
              padding: const EdgeInsets.symmetric(horizontal: 12),
              sliver: SliverToBoxAdapter(
                child: Wrap(
                  spacing: 4,
                  runSpacing: 4,
                  children: [
                    for (final role in const {
                      '': '전체',
                      'user': '사용자',
                      'assistant': '어시스턴트',
                      'system': '시스템',
                      'developer': '개발자',
                      'reasoning': '추론',
                      'tool': '도구',
                      'unknown': '기타',
                    }.entries)
                      FilterChip(
                        label: Text(context.tr(role.value)),
                        labelStyle: Theme.of(context).textTheme.bodySmall,
                        labelPadding: const EdgeInsets.symmetric(horizontal: 2),
                        materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
                        visualDensity: VisualDensity.compact,
                        shape: RoundedRectangleBorder(
                          borderRadius: BorderRadius.circular(5),
                        ),
                        selected: role.key.isEmpty
                            ? selected.isEmpty
                            : selected.contains(role.key),
                        onSelected: (_) => ref
                            .read(chatMessageRolesProvider(target).notifier)
                            .toggle(role.key),
                      ),
                  ],
                ),
              ),
            ),
            ...messages.when<List<Widget>>(
              loading: () => const [
                SliverFillRemaining(
                  hasScrollBody: false,
                  child: Center(child: CircularProgressIndicator()),
                ),
              ],
              error: (_, _) => [
                SliverToBoxAdapter(
                  child: Column(
                    children: [
                      const Text('대화를 불러오지 못했습니다.'),
                      TextButton(
                        onPressed: () => ref.invalidate(provider),
                        child: const Text('다시 시도'),
                      ),
                    ],
                  ),
                ),
              ],
              data: (state) {
                final rows = chatTranscriptRows(state.page.messages);
                final hasOlder = state.page.nextCursor != null;
                final indices = {
                  for (var i = 0; i < rows.length; i++)
                    rows[i].key: rows.length - 1 - i,
                };
                return [
                  SliverPadding(
                    padding: const EdgeInsets.fromLTRB(12, 8, 12, 8),
                    sliver: SliverToBoxAdapter(
                      child: Text(
                        context.tr('메시지 {count}개', {
                          'count': state.page.messages.length,
                        }),
                        style: Theme.of(context).textTheme.bodySmall,
                      ),
                    ),
                  ),
                  if (hasOlder)
                    SliverToBoxAdapter(
                      child: TextButton(
                        onPressed: state.isLoadingMore
                            ? null
                            : () => ref.read(provider.notifier).loadMore(),
                        child: Text(
                          state.isLoadingMore
                              ? '불러오는 중…'
                              : state.loadMoreFailed
                              ? '이전 메시지 다시 불러오기'
                              : '이전 메시지 보기',
                        ),
                      ),
                    ),
                  if (rows.isEmpty)
                    const SliverToBoxAdapter(
                      child: Padding(
                        padding: EdgeInsets.all(AppSizes.p32),
                        child: Center(child: Text('표시할 메시지가 없습니다.')),
                      ),
                    )
                  else
                    SliverPadding(
                      padding: const EdgeInsets.symmetric(horizontal: 12),
                      sliver: DecoratedSliver(
                        decoration: BoxDecoration(
                          border: Border.all(
                            color: context.colors.borderStrong,
                          ),
                          borderRadius: BorderRadius.circular(6),
                        ),
                        sliver: SliverPadding(
                          padding: const EdgeInsets.fromLTRB(13, 16, 13, 0),
                          sliver: SliverList.builder(
                            itemCount: rows.length,
                            findChildIndexCallback: (key) => indices[key],
                            itemBuilder: (context, index) =>
                                rows[rows.length - 1 - index].render(
                                  provider: widget.session.provider,
                                  taskId: widget.taskId,
                                  sessionId: widget.session.id,
                                ),
                          ),
                        ),
                      ),
                    ),
                ];
              },
            ),
          ],
        ),
        if (_showLatest)
          Positioned(
            bottom: 16,
            right: 16,
            child: IconButton.filledTonal(
              tooltip: context.tr('최신 메시지로 이동'),
              icon: const Icon(Icons.arrow_downward),
              onPressed: () {
                if (MediaQuery.disableAnimationsOf(context)) {
                  _scroll.jumpTo(_scroll.position.maxScrollExtent);
                } else {
                  _scroll.animateTo(
                    _scroll.position.maxScrollExtent,
                    duration: Durations.short4,
                    curve: Curves.easeOut,
                  );
                }
              },
            ),
          ),
      ],
    );
  }
}

class _ChatMessageSearchField extends ConsumerStatefulWidget {
  const _ChatMessageSearchField({required this.target, super.key});

  final ({String taskId, ChatSession session}) target;

  @override
  ConsumerState<_ChatMessageSearchField> createState() =>
      _ChatMessageSearchFieldState();
}

class _ChatMessageSearchFieldState
    extends ConsumerState<_ChatMessageSearchField> {
  late final TextEditingController _search;
  late String _committedQuery;

  @override
  void initState() {
    super.initState();
    _committedQuery = ref.read(chatMessageQueryProvider(widget.target));
    _search = TextEditingController(text: _committedQuery);
  }

  void _syncCommittedQuery(String query) {
    if (query == _committedQuery) return;
    _committedQuery = query;
    if (_search.text != query) {
      _search.value = TextEditingValue(
        text: query,
        selection: TextSelection.collapsed(offset: query.length),
      );
    }
  }

  @override
  void didUpdateWidget(covariant _ChatMessageSearchField oldWidget) {
    super.didUpdateWidget(oldWidget);
    _syncCommittedQuery(ref.read(chatMessageQueryProvider(widget.target)));
  }

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final query = chatMessageQueryProvider(widget.target);
    ref.listen(query, (_, next) => _syncCommittedQuery(next));
    return TextFormField(
      controller: _search,
      onChanged: (_) => setState(() {}),
      textInputAction: TextInputAction.search,
      onFieldSubmitted: (value) => ref.read(query.notifier).search(value),
      decoration: InputDecoration(
        hintText: context.tr('메시지 검색'),
        isDense: true,
        contentPadding: const EdgeInsets.symmetric(horizontal: 8, vertical: 7),
        prefixIconConstraints: const BoxConstraints.tightFor(width: 34),
        suffixIconConstraints: const BoxConstraints.tightFor(
          width: 34,
          height: 34,
        ),
        prefixIcon: const Icon(Icons.search, size: 16),
        suffixIcon: _search.text.isEmpty
            ? null
            : IconButton(
                tooltip: context.tr('검색 지우기'),
                icon: Icon(Icons.clear),
                onPressed: () {
                  setState(_search.clear);
                  ref.read(query.notifier).search('');
                },
              ),
      ),
    );
  }
}
