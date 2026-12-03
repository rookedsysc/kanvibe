import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/l10n/app_localizations.dart';
import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/providers.dart';
import '../application/chat_history_controller.dart';
import '../domain/chat_history.dart';
import 'chat_conversation_view.dart';
import 'chat_provider_badge.dart';

class ChatHistoryScreen extends ConsumerStatefulWidget {
  const ChatHistoryScreen({
    required this.taskId,
    this.embedded = false,
    super.key,
  });
  final String taskId;
  final bool embedded;

  @override
  ConsumerState<ChatHistoryScreen> createState() => _ChatHistoryScreenState();
}

class _ChatHistoryScreenState extends ConsumerState<ChatHistoryScreen> {
  final _navigator = GlobalKey<NavigatorState>();
  final _search = TextEditingController();
  final Set<String> _providers = {};
  ChatSession? _selected;
  static const _sessionListWidth = 320.0;

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  void _searchHistory(String query) {
    setState(() => _selected = null);
    ref.read(chatHistoryProvider(widget.taskId).notifier).search(query);
  }

  @override
  Widget build(BuildContext context) {
    ref.listen(
      connectionControllerProvider.select((state) => state.value?.activeId),
      (previous, next) {
        if (previous != next) {
          setState(() {
            _selected = null;
            _providers.clear();
          });
        }
      },
    );
    final provider = chatHistoryProvider(widget.taskId);
    final body = LayoutBuilder(
      builder: (context, constraints) {
        final isWide = isTabletLayout(constraints);
        final list = Column(
          key: const ValueKey('chat-session-list'),
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 14, 12, 10),
              child: Text(
                context.tr('대화 세션'),
                style: Theme.of(context).textTheme.titleMedium,
              ),
            ),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 12),
              child: TextField(
                controller: _search,
                onChanged: (_) => setState(() {}),
                decoration: InputDecoration(
                  hintText: context.tr('세션 검색'),
                  prefixIcon: const Icon(Icons.search, size: 16),
                  prefixIconConstraints: const BoxConstraints.tightFor(
                    width: 34,
                  ),
                  isDense: true,
                  contentPadding: const EdgeInsets.symmetric(
                    horizontal: 8,
                    vertical: 7,
                  ),
                  suffixIconConstraints: const BoxConstraints.tightFor(
                    width: 34,
                    height: 34,
                  ),
                  suffixIcon: _search.text.isEmpty
                      ? null
                      : IconButton(
                          tooltip: context.tr('검색 지우기'),
                          icon: const Icon(Icons.close, size: 16),
                          onPressed: () {
                            setState(() => _search.clear());
                            _searchHistory('');
                          },
                        ),
                ),
                textInputAction: TextInputAction.search,
                onSubmitted: (query) => _searchHistory(query),
              ),
            ),
            Expanded(
              child: ref
                  .watch(provider)
                  .when(
                    loading: () =>
                        const Center(child: CircularProgressIndicator()),
                    error: (_, _) =>
                        _HistoryRetry(onRetry: () => ref.invalidate(provider)),
                    data: (state) {
                      final sessions = state.page.sessions
                          .where(
                            (session) =>
                                _providers.isEmpty ||
                                _providers.contains(session.provider),
                          )
                          .toList();
                      final providers = {
                        ...state.page.providers,
                        ...state.page.sessions.map(
                          (session) => session.provider,
                        ),
                      };
                      return Column(
                        children: [
                          if (providers.isNotEmpty)
                            SizedBox(
                              height: 48,
                              child: ListView(
                                scrollDirection: Axis.horizontal,
                                padding: const EdgeInsets.symmetric(
                                  horizontal: 12,
                                ),
                                children: [
                                  for (final agent in <String?>[
                                    null,
                                    ...providers,
                                  ])
                                    Padding(
                                      padding: const EdgeInsets.only(right: 4),
                                      child: FilterChip(
                                        label: Text(
                                          agent == null
                                              ? context.tr('전체')
                                              : [
                                                  chatProviderName(agent),
                                                  if (state
                                                          .page
                                                          .providerCounts[agent]
                                                      case final count?)
                                                    count
                                                  else if (state
                                                          .page
                                                          .nextCursor ==
                                                      null)
                                                    state.page.sessions
                                                        .where(
                                                          (s) =>
                                                              s.provider ==
                                                              agent,
                                                        )
                                                        .length,
                                                ].join(' '),
                                        ),
                                        selected: agent == null
                                            ? _providers.isEmpty
                                            : _providers.contains(agent),
                                        labelStyle: Theme.of(context)
                                            .textTheme
                                            .bodySmall,
                                        visualDensity: VisualDensity.compact,
                                        labelPadding:
                                            const EdgeInsets.symmetric(
                                              horizontal: 2,
                                            ),
                                        shape: RoundedRectangleBorder(
                                          borderRadius: BorderRadius.circular(
                                            5,
                                          ),
                                        ),
                                        onSelected: (_) => setState(() {
                                          if (agent == null) {
                                            _providers.clear();
                                          } else if (!_providers.remove(
                                            agent,
                                          )) {
                                            _providers.add(agent);
                                          }
                                        }),
                                      ),
                                    ),
                                ],
                              ),
                            ),
                          Padding(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 12,
                              vertical: AppSizes.p8,
                            ),
                            child: Align(
                              alignment: Alignment.centerLeft,
                              child: Text(
                                context.tr('{count}개 세션', {
                                  'count': sessions.length,
                                }),
                                style: Theme.of(context).textTheme.bodySmall,
                              ),
                            ),
                          ),
                          Expanded(
                            child: RefreshIndicator(
                              onRefresh: () async {
                                ref.invalidate(provider);
                                await ref.read(provider.future);
                              },
                              child: ListView.builder(
                                key: PageStorageKey(
                                  'chat-history:${widget.taskId}:${_providers.join(',')}',
                                ),
                                physics: const AlwaysScrollableScrollPhysics(),
                                padding: const EdgeInsets.symmetric(
                                  horizontal: 12,
                                ),
                                itemCount: sessions.length + 1,
                                itemBuilder: (context, index) {
                                  if (index == sessions.length) {
                                    return Padding(
                                      padding: const EdgeInsets.all(
                                        AppSizes.p16,
                                      ),
                                      child: state.page.nextCursor != null
                                          ? TextButton(
                                              onPressed: state.isLoadingMore
                                                  ? null
                                                  : () => ref
                                                        .read(provider.notifier)
                                                        .loadMore(),
                                              child: Text(
                                                state.isLoadingMore
                                                    ? '불러오는 중…'
                                                    : state.loadMoreFailed
                                                    ? '목록 다시 불러오기'
                                                    : '대화 더 보기',
                                              ),
                                            )
                                          : sessions.isEmpty
                                          ? Center(
                                              child: Text(
                                                _search.text.isNotEmpty ||
                                                        _providers.isNotEmpty
                                                    ? '검색 조건에 맞는 대화가 없습니다.'
                                                    : '이 태스크의 대화 기록이 없습니다.',
                                              ),
                                            )
                                          : const SizedBox.shrink(),
                                    );
                                  }
                                  final session = sessions[index];
                                  final date = session.updatedAt?.toLocal();
                                  return DecoratedBox(
                                    decoration: BoxDecoration(
                                      border: Border(
                                        bottom: BorderSide(
                                          color: context.colors.borderDefault,
                                        ),
                                      ),
                                    ),
                                    child: ListTile(
                                      key: ValueKey(session.key),
                                      selected:
                                          isWide &&
                                          _selected?.key == session.key,
                                      contentPadding:
                                          const EdgeInsets.symmetric(
                                            horizontal: 7,
                                            vertical: 5,
                                          ),
                                      horizontalTitleGap: 8,
                                      minLeadingWidth: 0,
                                      leading: ChatProviderBadge(
                                        session.provider,
                                        size: 30,
                                      ),
                                      title: Text(
                                        session.title,
                                        maxLines: 2,
                                        overflow: TextOverflow.ellipsis,
                                        style: Theme.of(context)
                                            .textTheme
                                            .bodyMedium
                                            ?.copyWith(
                                              fontWeight: FontWeight.w600,
                                            ),
                                      ),
                                      subtitle: Column(
                                        crossAxisAlignment:
                                            CrossAxisAlignment.start,
                                        children: [
                                          if (session.preview != null &&
                                              session.preview != session.title)
                                            Text(
                                              session.preview!,
                                              maxLines: 1,
                                              overflow: TextOverflow.ellipsis,
                                              style: Theme.of(context)
                                                  .textTheme
                                                  .bodySmall,
                                            ),
                                          Text(
                                            [
                                              chatProviderName(
                                                session.provider,
                                              ),
                                              if (session.messageCount > 0)
                                                context.tr('메시지 {count}개', {
                                                  'count': session.messageCount,
                                                }),
                                            ].join(' · '),
                                            style: Theme.of(context)
                                                .textTheme
                                                .bodySmall,
                                          ),
                                          if (date != null)
                                            Text(
                                              _sessionDate(context, date),
                                              style: Theme.of(context)
                                                  .textTheme
                                                  .bodySmall,
                                            ),
                                        ],
                                      ),
                                      trailing: const Icon(
                                        Icons.chevron_right,
                                        size: 16,
                                      ),
                                      onTap: () {
                                        if (isWide) {
                                          setState(() => _selected = session);
                                        } else {
                                          Navigator.of(context).push(
                                            MaterialPageRoute<void>(
                                              builder: (_) =>
                                                  ChatMessagesScreen(
                                                    taskId: widget.taskId,
                                                    session: session,
                                                    embedded: widget.embedded,
                                                  ),
                                            ),
                                          );
                                        }
                                      },
                                    ),
                                  );
                                },
                              ),
                            ),
                          ),
                        ],
                      );
                    },
                  ),
            ),
          ],
        );
        if (!isWide) return list;
        final selected = _selected;
        return Row(
          children: [
            SizedBox(width: _sessionListWidth, child: list),
            const VerticalDivider(width: 1, color: AppColors.borderDefault),
            Expanded(
              child: selected == null
                  ? const Center(child: Text('목록에서 대화를 선택하세요.'))
                  : Column(
                      children: [
                        ListTile(
                          title: Text(
                            selected.title,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                          ),
                          subtitle: Text(selected.provider),
                        ),
                        const Divider(
                          height: 1,
                          color: AppColors.borderDefault,
                        ),
                        Expanded(
                          child: ChatConversationView(
                            key: ValueKey(selected.key),
                            taskId: widget.taskId,
                            session: selected,
                          ),
                        ),
                      ],
                    ),
            ),
          ],
        );
      },
    );
    if (widget.embedded) {
      return NavigatorPopHandler<void>(
        onPopWithResult: (_) => _navigator.currentState?.pop(),
        child: Navigator(
          key: _navigator,
          pages: [MaterialPage<void>(child: body)],
          onDidRemovePage: (_) {},
        ),
      );
    }
    return Scaffold(
      appBar: AppBar(title: Text(context.tr('대화 기록'))),
      body: SafeArea(child: body),
    );
  }
}

String _sessionDate(BuildContext context, DateTime date) {
  final localizations = MaterialLocalizations.of(context);
  final dateText = Localizations.localeOf(context).languageCode == 'ko'
      ? '${(date.year % 100).toString().padLeft(2, '0')}. ${date.month}. ${date.day}.'
      : localizations.formatCompactDate(date);
  final timeText = localizations.formatTimeOfDay(
    TimeOfDay.fromDateTime(date),
    alwaysUse24HourFormat: MediaQuery.alwaysUse24HourFormatOf(context),
  );
  return '$dateText $timeText';
}

class ChatMessagesScreen extends StatelessWidget {
  const ChatMessagesScreen({
    required this.taskId,
    required this.session,
    this.embedded = false,
    super.key,
  });
  final String taskId;
  final ChatSession session;
  final bool embedded;

  @override
  Widget build(BuildContext context) {
    final date = session.updatedAt?.toLocal();
    final title = Row(
      children: [
        ChatProviderBadge(session.provider, size: 20),
        const SizedBox(width: 6),
        Expanded(
          child: Text(
            session.title,
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
            style: Theme.of(context).textTheme.titleMedium,
          ),
        ),
      ],
    );
    final body = ChatConversationView(
      taskId: taskId,
      session: session,
      heading: embedded
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Align(
                  alignment: Alignment.centerLeft,
                  child: TextButton.icon(
                    style: TextButton.styleFrom(
                      visualDensity: VisualDensity.compact,
                    ),
                    icon: const Icon(Icons.chevron_left, size: 15),
                    label: Text(context.tr('세션 목록')),
                    onPressed: () => Navigator.of(context).pop(),
                  ),
                ),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 12),
                  child: title,
                ),
                Padding(
                  padding: const EdgeInsets.fromLTRB(38, 4, 12, 4),
                  child: Text(
                    [
                      chatProviderName(session.provider),
                      if (date != null) _sessionDate(context, date),
                    ].join(' · '),
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                ),
              ],
            )
          : null,
    );
    return embedded
        ? Material(
            color: Theme.of(context).brightness == Brightness.dark
                ? AppColors.taskDockBackground
                : context.colors.bgPage,
            child: body,
          )
        : Scaffold(
            appBar: AppBar(title: title),
            body: SafeArea(child: body),
          );
  }
}

class _HistoryRetry extends StatelessWidget {
  const _HistoryRetry({required this.onRetry});
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) => Center(
    child: Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        const Text('대화를 불러오지 못했습니다.'),
        TextButton(onPressed: onRetry, child: const Text('다시 시도')),
      ],
    ),
  );
}
