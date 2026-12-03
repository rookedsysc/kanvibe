import '../../../common/widgets/management_colors.dart';
import '../../../common/l10n/app_localizations.dart';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/constants/app_theme.dart';
import '../../../common/network/desktop_connection.dart';
import '../../../common/providers.dart';
import '../../board/presentation/widgets/board_navigation.dart';

/// 데스크탑을 처음 연결하거나 목록에 새 PC를 추가하는 화면.
class ConnectionScreen extends ConsumerStatefulWidget {
  const ConnectionScreen({
    this.isAdding = false,
    this.showNavigation = false,
    super.key,
  });

  final bool isAdding;
  final bool showNavigation;

  @override
  ConsumerState<ConnectionScreen> createState() => _ConnectionScreenState();
}

class _ConnectionScreenState extends ConsumerState<ConnectionScreen> {
  final _formKey = GlobalKey<FormState>();
  final _hostController = TextEditingController();
  final _nameController = TextEditingController();
  final _portController = TextEditingController(
    text: '${DesktopConnection.defaultPort}',
  );
  final _codeController = TextEditingController();

  bool _isConnecting = false;
  String? _failureMessage;

  @override
  void dispose() {
    _hostController.dispose();
    _nameController.dispose();
    _portController.dispose();
    _codeController.dispose();
    super.dispose();
  }

  Future<void> _connect() async {
    if (!_formKey.currentState!.validate()) {
      return;
    }

    setState(() {
      _isConnecting = true;
      _failureMessage = null;
    });

    ConnectFailure? failureReason;
    try {
      failureReason = await ref
          .read(connectionControllerProvider.notifier)
          .connect(
            host: _hostController.text.trim(),
            port: int.parse(_portController.text.trim()),
            code: _codeController.text.trim(),
            name: _nameController.text.trim(),
          );
    } catch (_) {
      if (mounted) {
        setState(() {
          _isConnecting = false;
          _failureMessage = '데스크탑에 연결하지 못했습니다. 주소와 네트워크를 확인해 주세요.';
        });
      }
      return;
    }

    if (!mounted) {
      return;
    }
    if (failureReason == null && widget.isAdding) {
      Navigator.of(
        context,
        rootNavigator: true,
      ).popUntil((route) => route.isFirst);
      return;
    }
    setState(() {
      _isConnecting = false;
      _failureMessage = failureReason == null
          ? null
          : _connectFailureMessage(failureReason);
    });
  }

  String _connectFailureMessage(ConnectFailure reason) => switch (reason) {
    ConnectFailure.rejectedCode => '코드가 맞지 않거나 만료되었습니다.',
    ConnectFailure.alreadyPaired => '이미 등록된 PC입니다. 목록에서 선택해 주세요.',
  };

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: context.managementPage,
      bottomNavigationBar: widget.showNavigation
          ? const BoardNavigation(settingsSelected: true)
          : null,
      appBar: AppBar(
        backgroundColor: context.managementPage,
        toolbarHeight: 44,
        title: Text(
          context.tr('데스크톱 연결'),
          style: Theme.of(context).textTheme.bodySmall,
        ),
      ),
      body: SafeArea(
        child: Align(
          alignment: Alignment.topCenter,
          child: SingleChildScrollView(
            padding: const EdgeInsets.fromLTRB(14, 20, 14, 24),
            child: ConstrainedBox(
              constraints: BoxConstraints(maxWidth: 580),
              child: Form(
                key: _formKey,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Text(
                      context.tr('데스크톱 연결'),
                      style: Theme.of(context).textTheme.headlineSmall
                          ?.copyWith(fontWeight: FontWeight.w600),
                    ),
                    const SizedBox(height: 32),
                    DecoratedBox(
                      decoration: BoxDecoration(
                        color: context.managementCard,
                        borderRadius: BorderRadius.circular(7),
                        border: Border.all(color: context.managementBorder),
                      ),
                      child: Padding(
                        padding: const EdgeInsets.all(16),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            TextFormField(
                              controller: _nameController,
                              decoration: InputDecoration(
                                labelText: context.tr('PC 이름 (선택)'),
                              ),
                              textInputAction: TextInputAction.next,
                            ),
                            SizedBox(height: AppSizes.p16),
                            Row(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Expanded(
                                  flex: 2,
                                  child: TextFormField(
                                    controller: _hostController,
                                    decoration: InputDecoration(
                                      labelText: context.tr('데스크탑 주소'),
                                    ),
                                    keyboardType: TextInputType.url,
                                    autocorrect: false,
                                    style: monoStyle(
                                      fontSize: 14,
                                      color: context.colors.textPrimary,
                                    ),
                                    validator: (value) =>
                                        (value ?? '').trim().isEmpty
                                        ? context.tr('주소를 입력해 주세요')
                                        : null,
                                  ),
                                ),
                                const SizedBox(width: 8),
                                Expanded(
                                  child: TextFormField(
                                    controller: _portController,
                                    decoration: InputDecoration(
                                      labelText: context.tr('포트'),
                                    ),
                                    keyboardType: TextInputType.number,
                                    inputFormatters: [
                                      FilteringTextInputFormatter.digitsOnly,
                                    ],
                                    style: monoStyle(
                                      fontSize: 14,
                                      color: context.colors.textPrimary,
                                    ),
                                    validator: (value) {
                                      final port = int.tryParse(
                                        (value ?? '').trim(),
                                      );
                                      return port == null ||
                                              port < 1 ||
                                              port > 65535
                                          ? context.tr(
                                              '1~65535 사이의 포트를 입력해 주세요',
                                            )
                                          : null;
                                    },
                                  ),
                                ),
                              ],
                            ),
                            SizedBox(height: AppSizes.p16),
                            TextFormField(
                              controller: _codeController,
                              decoration: InputDecoration(
                                labelText: context.tr('연결 코드'),
                                helperText: context.tr('데스크탑 화면에 뜬 6자리 숫자'),
                              ),
                              keyboardType: TextInputType.number,
                              inputFormatters: [
                                FilteringTextInputFormatter.digitsOnly,
                                LengthLimitingTextInputFormatter(6),
                              ],
                              style: monoStyle(
                                fontSize: 20,
                                color: context.colors.textPrimary,
                              ),
                              validator: (value) =>
                                  (value ?? '').trim().length != 6
                                  ? context.tr('6자리를 입력해 주세요')
                                  : null,
                            ),
                            if (_failureMessage != null) ...[
                              SizedBox(height: AppSizes.p16),
                              Text(
                                context.tr(_failureMessage!),
                                style: Theme.of(context).textTheme.bodySmall
                                    ?.copyWith(color: AppColors.statusError),
                              ),
                            ],
                            SizedBox(height: AppSizes.p24),
                            Align(
                              alignment: Alignment.centerRight,
                              child: FilledButton(
                                style: FilledButton.styleFrom(
                                  minimumSize: const Size(72, 44),
                                  backgroundColor: context.managementAccent,
                                ),
                                onPressed: _isConnecting ? null : _connect,
                                child: _isConnecting
                                    ? SizedBox(
                                        width: 20,
                                        height: 20,
                                        child: CircularProgressIndicator(
                                          strokeWidth: 2,
                                        ),
                                      )
                                    : Text(context.tr('연결')),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
