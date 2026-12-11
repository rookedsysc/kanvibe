import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/l10n/app_localizations.dart';
import '../../board/presentation/widgets/board_navigation.dart';
import '../application/task_details_controller.dart';
import 'task_detail_screen.dart';

/// A platform task link is resolved against the currently paired desktop.
Route<void>? taskLinkRoute(RouteSettings settings) {
  final uri = Uri.tryParse(settings.name ?? '');
  if (uri == null ||
      (uri.hasScheme && (uri.scheme != 'kanvibe' || uri.host != 'app')) ||
      uri.pathSegments.length != 2 ||
      uri.pathSegments.first != 'task' ||
      uri.pathSegments.last.isEmpty) {
    return null;
  }
  return MaterialPageRoute<void>(
    settings: settings,
    builder: (_) => _TaskLinkScreen(
      taskId: uri.pathSegments.last,
      windowId: uri.queryParameters['windowId'],
      paneId: uri.queryParameters['paneId'],
    ),
  );
}

class _TaskLinkScreen extends ConsumerStatefulWidget {
  const _TaskLinkScreen({required this.taskId, this.windowId, this.paneId});
  final String taskId;
  final String? windowId;
  final String? paneId;

  @override
  ConsumerState<_TaskLinkScreen> createState() => _TaskLinkState();
}

class _TaskLinkState extends ConsumerState<_TaskLinkScreen> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        ref
            .read(boardDestinationProvider.notifier)
            .select(BoardDestination.list);
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final task = ref.watch(taskDetailsProvider(widget.taskId));
    return task.when(
      loading: () =>
          const Scaffold(body: Center(child: CircularProgressIndicator())),
      error: (_, _) => Scaffold(
        appBar: AppBar(),
        body: Center(
          child: TextButton(
            onPressed: () => ref.invalidate(taskDetailsProvider(widget.taskId)),
            child: Text(context.tr('태스크 정보를 읽지 못했습니다.')),
          ),
        ),
      ),
      data: (task) => TaskDetailScreen(
        task: task,
        returnToList: true,
        initialWindowId: widget.windowId,
        initialPaneId: widget.paneId,
      ),
    );
  }
}
