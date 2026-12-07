import '../../../common/widgets/management_colors.dart';
import '../../../common/l10n/app_localizations.dart';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/constants/app_theme.dart';
import '../../../common/network/desktop_connection.dart';
import '../../../common/providers.dart';
import '../domain/saved_connections.dart';
import '../../board/presentation/widgets/board_navigation.dart';
import 'connection_screen.dart';

/// 페어링한 PC를 보관하고 현재 작업할 PC를 고르는 화면.
class DesktopConnectionsScreen extends ConsumerStatefulWidget {
  const DesktopConnectionsScreen({super.key, this.embedded = false});
  final bool embedded;

  @override
  ConsumerState<DesktopConnectionsScreen> createState() =>
      _DesktopConnectionsScreenState();
}

class _DesktopConnectionsScreenState
    extends ConsumerState<DesktopConnectionsScreen> {
  String? _busyId;

  Future<void> _select(DesktopConnection connection) async {
    if (_busyId != null) return;
    setState(() => _busyId = connection.id);
    try {
      await ref
          .read(connectionControllerProvider.notifier)
          .select(connection.id);
      if (mounted && Navigator.of(context, rootNavigator: true).canPop()) {
        Navigator.of(
          context,
          rootNavigator: true,
        ).popUntil((route) => route.isFirst);
      }
    } catch (_) {
      if (mounted) _showMessage('PC를 선택하지 못했습니다. 다시 시도해 주세요.');
    } finally {
      if (mounted) setState(() => _busyId = null);
    }
  }

  Future<void> _rename(DesktopConnection connection) async {
    if (_busyId != null) return;
    setState(() => _busyId = connection.id);
    var name = connection.name;
    try {
      final newName = await showDialog<String>(
        context: context,
        builder: (context) => AlertDialog(
          title: Text(context.tr('PC 이름 수정')),
          content: TextFormField(
            initialValue: name,
            autofocus: true,
            decoration: InputDecoration(
              labelText: context.tr('PC 이름 (선택)'),
              helperText: context.tr('비워 두면 주소를 표시합니다.'),
            ),
            onChanged: (value) => name = value,
            onFieldSubmitted: (value) => Navigator.of(context).pop(value),
          ),
          actions: [
            OutlinedButton(
              style: dialogCancelButtonStyle(context),
              onPressed: () => Navigator.of(context).pop(),
              child: Text(context.tr('취소')),
            ),
            FilledButton(
              style: dialogConfirmButtonStyle,
              onPressed: () => Navigator.of(context).pop(name),
              child: Text(context.tr('저장')),
            ),
          ],
        ),
      );
      if (newName == null || !mounted) return;
      await ref
          .read(connectionControllerProvider.notifier)
          .rename(connection.id, newName);
    } catch (_) {
      if (mounted) _showMessage('PC 이름을 저장하지 못했습니다. 다시 시도해 주세요.');
    } finally {
      if (mounted) setState(() => _busyId = null);
    }
  }

  Future<void> _remove(DesktopConnection connection) async {
    if (_busyId != null) return;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('{name} 삭제', {'name': connection.displayName})),
        content: Text(
          context.tr('이 PC의 연결 정보를 삭제합니다. 다시 연결하려면 PC에서 새 코드를 받아야 합니다.'),
        ),
        actions: [
          OutlinedButton(
            style: dialogCancelButtonStyle(context),
            onPressed: () => Navigator.of(context).pop(false),
            child: Text(context.tr('취소')),
          ),
          TextButton(
            style: dialogDangerButtonStyle(context),
            onPressed: () => Navigator.of(context).pop(true),
            child: Text(context.tr('삭제')),
          ),
        ],
      ),
    );
    if (confirmed != true || !mounted) return;

    final wasActive =
        ref.read(connectionControllerProvider).value?.activeId == connection.id;
    setState(() => _busyId = connection.id);
    try {
      final toldDesktop = await ref
          .read(connectionControllerProvider.notifier)
          .remove(connection.id);
      if (!mounted) return;
      if (wasActive && Navigator.of(context, rootNavigator: true).canPop()) {
        Navigator.of(
          context,
          rootNavigator: true,
        ).popUntil((route) => route.isFirst);
      }
      if (!toldDesktop) {
        _showMessage('PC에 알리지 못했습니다. PC의 KanVibe 설정에서도 이 기기를 삭제해 주세요.');
      }
    } catch (_) {
      if (mounted) _showMessage('PC 연결 정보를 삭제하지 못했습니다. 다시 시도해 주세요.');
    } finally {
      if (mounted) setState(() => _busyId = null);
    }
  }

  void _showMessage(String message) {
    ScaffoldMessenger.of(context)
        .showSnackBar(SnackBar(content: Text(context.tr(message))));
  }

  void _add({required bool showNavigation}) {
    if (_busyId != null) return;
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) =>
            ConnectionScreen(isAdding: true, showNavigation: showNavigation),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final registry =
        ref.watch(connectionControllerProvider).value ?? SavedConnections();

    final showNavigation =
        !widget.embedded &&
        registry.activeId != null &&
        Navigator.of(context).canPop();
    return Scaffold(
      backgroundColor: context.managementPage,
      appBar: widget.embedded
          ? null
          : AppBar(
              backgroundColor: context.managementPage,
              toolbarHeight: 44,
              title: Text(
                context.tr('데스크톱 연결'),
                style: Theme.of(context).textTheme.bodySmall,
              ),
            ),
      bottomNavigationBar: showNavigation
          ? const BoardNavigation(settingsSelected: true)
          : null,
      body: SafeArea(
        child: ListView(
          padding: const EdgeInsets.fromLTRB(14, 20, 14, 24),
          children: [
            Text(
              context.tr('데스크톱 연결 관리'),
              style: Theme.of(context).textTheme.headlineSmall
                  ?.copyWith(fontWeight: FontWeight.w600),
            ),
            const SizedBox(height: 36),
            Text(
              context.tr('등록된 데스크톱'),
              style: Theme.of(context).textTheme.titleSmall,
            ),
            const SizedBox(height: 10),
            if (registry.activeId == null && registry.connections.isNotEmpty)
              Text(context.tr('작업할 PC를 선택해 주세요.')),
            if (registry.connections.isNotEmpty)
              Ink(
                decoration: BoxDecoration(
                  color: context.managementCard,
                  borderRadius: BorderRadius.circular(7),
                  border: Border.all(color: context.managementBorder),
                ),
                child: ListView.separated(
                  shrinkWrap: true,
                  physics: const NeverScrollableScrollPhysics(),
                  itemCount: registry.connections.length,
                  separatorBuilder: (_, _) => const Divider(height: 1),
                  itemBuilder: (context, index) {
                    final connection = registry.connections[index];
                    final selected = connection.id == registry.activeId;
                    return ListTile(
                      key: ValueKey('pc-${connection.id}'),
                      contentPadding: EdgeInsets.symmetric(
                        horizontal: AppSizes.p16,
                        vertical: AppSizes.p4,
                      ),
                      minTileHeight: AppSizes.minTouchTarget,

                      title: Text(
                        connection.displayName,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                      subtitle: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            connection.address,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: monoStyle(fontSize: 12),
                          ),
                          if (selected) Text(context.tr('현재 사용 중')),
                          if (!connection.isEncrypted)
                            Text(
                              context.tr(
                                '암호화되지 않은 연결입니다. PC에서 새 코드를 받아 다시 연결해 주세요.',
                              ),
                              style: Theme.of(context).textTheme.bodySmall
                                  ?.copyWith(color: AppColors.statusError),
                            ),
                        ],
                      ),
                      selected: selected,
                      selectedTileColor: Colors.transparent,
                      selectedColor: context.colors.textPrimary,
                      trailing: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          if (selected)
                            Icon(
                              Icons.check_circle,
                              color: AppColors.brandPrimary,
                            )
                          else
                            TextButton(
                              onPressed: _busyId == null
                                  ? () => _select(connection)
                                  : null,
                              child: Text(context.tr('선택')),
                            ),
                          IconButton(
                            onPressed: _busyId == null
                                ? () => _rename(connection)
                                : null,
                            tooltip: context.tr('{name} 이름 수정', {
                              'name': connection.displayName,
                            }),
                            icon: Icon(Icons.edit_outlined),
                          ),
                          IconButton(
                            onPressed: _busyId == null
                                ? () => _remove(connection)
                                : null,
                            tooltip: context.tr('{name} 삭제', {
                              'name': connection.displayName,
                            }),
                            icon: Icon(Icons.delete_outline),
                          ),
                        ],
                      ),
                      onTap: _busyId == null ? () => _select(connection) : null,
                    );
                  },
                ),
              )
            else
              Text(context.tr('연결된 PC가 없습니다.')),
            const SizedBox(height: 22),
            Align(
              alignment: Alignment.centerLeft,
              child: FilledButton.icon(
                style: FilledButton.styleFrom(minimumSize: const Size(0, 44)),
                onPressed: _busyId == null
                    ? () => _add(showNavigation: showNavigation)
                    : null,
                icon: const Icon(Icons.add, size: 16),
                label: Text(context.tr('PC 추가')),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
