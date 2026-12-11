import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/constants/app_sizes.dart';
import '../../../../common/l10n/app_localizations.dart';
import '../../../../common/providers.dart';
import '../../../../common/network/desktop_connection.dart';
import '../../../board/presentation/widgets/board_navigation.dart';
import '../../../board/presentation/widgets/header_usage_indicators.dart';
import 'usage_provider_card.dart';
import '../../application/ai_accounts_controller.dart';
import '../../domain/ai_account.dart';
import 'ai_request_failure.dart';
import '../../../../common/constants/app_theme.dart';

class AiAccountForm extends ConsumerStatefulWidget {
  const AiAccountForm({
    this.initialProvider = AiAccountProvider.claude,
    this.fullPage = false,
    this.showNavigation = true,
    this.existing,
    super.key,
  });
  final AiAccountProvider initialProvider;
  final bool fullPage;
  final bool showNavigation;
  final AiAccount? existing;
  @override
  ConsumerState<AiAccountForm> createState() => _AiAccountFormState();
}

class _AiAccountFormState extends ConsumerState<AiAccountForm> {
  final _form = GlobalKey<FormState>();
  final _name = TextEditingController();
  late AiAccountProvider _provider = widget.initialProvider;
  late final DesktopConnection? _original;

  bool get _sameConnection {
    final active = ref
        .read(connectionControllerProvider)
        .value
        ?.activeConnection;
    return active != null &&
        active.id == _original?.id &&
        active.token == _original?.token;
  }

  @override
  void initState() {
    super.initState();
    // Capture the PC before the form can submit to a different connection.
    _original = ref.read(connectionControllerProvider).value?.activeConnection;
  }

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    if (!_sameConnection) return;
    if (widget.existing case final account?) {
      Navigator.of(context).pop(account);
      return;
    }
    if (!_form.currentState!.validate()) return;
    final name = _name.text.trim();
    final provider = _provider;
    final id = await ref
        .read(aiAccountActionsProvider.notifier)
        .add(provider, name);
    if (mounted && id != null) {
      Navigator.of(context).pop(
        AiAccount(
          accountId: id,
          provider: provider,
          label: name,
          accountName: name,
          isLoggedIn: false,
          isRemovable: true,
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final action = ref.watch(aiAccountActionsProvider);
    ref.watch(connectionControllerProvider);
    final disabled = action.isLoading || !_sameConnection;
    final form = Form(
      key: _form,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (!widget.fullPage)
            DropdownButtonFormField<AiAccountProvider>(
              initialValue: _provider,
              decoration: InputDecoration(labelText: context.tr('AI 제공자')),
              items: [
                for (final provider in AiAccountProvider.values)
                  DropdownMenuItem(
                    value: provider,
                    child: Text(provider.label),
                  ),
              ],
              onChanged: action.isLoading
                  ? null
                  : (value) {
                      if (value != null) setState(() => _provider = value);
                    },
            ),
          if (!widget.fullPage) const SizedBox(height: AppSizes.p16),
          if (widget.existing == null)
            TextFormField(
              controller: _name,
              enabled: !action.isLoading,
              decoration: InputDecoration(
                labelText: context.tr('계정 이름'),
                helperText: context.tr('영문·숫자·하이픈·밑줄, 최대 40자'),
              ),
              maxLength: 40,
              autofocus: !widget.fullPage,
              textInputAction: TextInputAction.done,
              onFieldSubmitted: (_) {
                if (!action.isLoading) _submit();
              },
              validator: (value) =>
                  RegExp(r'^[A-Za-z0-9_-][A-Za-z0-9._-]{0,39}$')
                      .hasMatch(value?.trim() ?? '')
                  ? null
                  : context.tr('이름을 확인해 주세요. 경로는 입력할 수 없습니다.'),
            ),
          const SizedBox(height: AppSizes.p8),
          Text(
            context.tr(
              widget.existing != null
                  ? '연결된 PC의 CLI에서 이 계정으로 로그인합니다.'
                  : 'PC에 계정 설정을 추가한 뒤 CLI 로그인 터미널을 엽니다.',
            ),
          ),
          if (!_sameConnection) Text(context.tr('선택한 PC가 변경되었습니다.')),
          if (action.hasError)
            Padding(
              padding: const EdgeInsets.only(top: AppSizes.p12),
              child: Text(
                context.tr(aiRequestErrorMessage(action.error)),
                style: TextStyle(color: Theme.of(context).colorScheme.error),
              ),
            ),
        ],
      ),
    );
    if (widget.fullPage) {
      final title = context.tr('{provider} 프로필 연결', {
        'provider': _provider.label,
      });
      return Scaffold(
        backgroundColor: context.quotaPage,
        appBar: AppBar(
          toolbarHeight: 44,
          title: Text(context.tr('프로필 연결')),
          actions: const [HeaderUsageIndicators()],
        ),
        bottomNavigationBar: widget.showNavigation
            ? const BoardNavigation(settingsSelected: true)
            : null,
        body: SafeArea(
          child: ListView(
            children: [
              Container(
                alignment: AlignmentDirectional.centerStart,
                constraints: const BoxConstraints(minHeight: 73),
                padding: const EdgeInsets.symmetric(horizontal: 16),
                decoration: BoxDecoration(
                  border: Border(
                    bottom: BorderSide(color: context.quotaBorder),
                  ),
                ),
                child: Text(
                  title,
                  style: const TextStyle(
                    fontSize: 23,
                    fontWeight: FontWeight.w700,
                  ),
                ),
              ),
              Padding(
                padding: const EdgeInsets.fromLTRB(14, 18, 14, 18),
                child: Card(
                  shape: RoundedRectangleBorder(
                    borderRadius: BorderRadius.circular(8),
                    side: BorderSide(color: context.quotaBorder),
                  ),
                  color: context.quotaSurface,
                  margin: EdgeInsets.zero,
                  elevation: 0,
                  child: Padding(
                    padding: const EdgeInsets.all(18),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          widget.existing?.label ?? context.tr('계정 추가'),
                          style: Theme.of(context).textTheme.titleMedium,
                        ),
                        const SizedBox(height: 10),
                        form,
                        const SizedBox(height: 8),
                        FilledButton.icon(
                          style: FilledButton.styleFrom(
                            minimumSize: const Size(0, 44),
                          ),
                          onPressed: disabled ? null : _submit,
                          icon: const Icon(Icons.person_outline, size: 17),
                          label: Text(context.tr('프로필 연결')),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      );
    }
    return AlertDialog(
      title: Text(context.tr('AI 계정 추가')),
      content: SingleChildScrollView(child: form),
      actions: [
        OutlinedButton(
          style: dialogCancelButtonStyle(context),
          onPressed: action.isLoading
              ? null
              : () => Navigator.of(context).pop(),
          child: Text(context.tr('취소')),
        ),
        FilledButton(
          style: dialogConfirmButtonStyle,
          onPressed: disabled ? null : _submit,
          child: Text(
            action.isLoading ? context.tr('추가하는 중…') : context.tr('추가하고 로그인'),
          ),
        ),
      ],
    );
  }
}
