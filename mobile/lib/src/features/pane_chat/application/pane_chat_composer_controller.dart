import 'dart:async';
import 'dart:math';

import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/network/desktop_connection.dart';
import '../../../common/network/desktop_client.dart';
import '../../../common/providers.dart';
import '../data/pane_chat_attachment_intake.dart';
import '../domain/pane_chat.dart';
import '../domain/pane_chat_attachment.dart';
import 'pane_chat_controller.dart';

typedef PaneChatComposerTarget = ({
  String connectionId,
  String taskId,
  String paneId,
  String conversationKey,
});

final paneChatComposerProvider = NotifierProvider.autoDispose
    .family<
      PaneChatComposerController,
      PaneChatComposerState,
      PaneChatComposerTarget
    >(PaneChatComposerController.new);

class PaneChatDraftAttachment {
  const PaneChatDraftAttachment({
    required this.localId,
    required this.file,
    this.id,
    this.isUploading = false,
    this.error,
  });
  final String localId;
  final PickedPaneChatAttachment file;
  final String? id;
  final bool isUploading;
  final String? error;
}

class PaneChatComposerState {
  const PaneChatComposerState({
    this.text = '',
    this.attachments = const [],
    this.suggestions = const [],
    this.isLoadingSuggestions = false,
    this.isSending = false,
    this.error,
    this.suggestionError,
    this.importedInputDraft,
  });
  final String text;

  /// 터미널 입력줄에서 가져온 초안. 같은 초안은 다시 가져오지 않고, 보낼 때 데스크톱이 터미널에서 지울 글로 함께 보낸다
  final String? importedInputDraft;
  final List<PaneChatDraftAttachment> attachments;
  final List<PaneChatSuggestion> suggestions;
  final bool isLoadingSuggestions, isSending;
  final String? error, suggestionError;
  bool get canSend =>
      !isSending &&
      attachments.every((a) => a.id != null) &&
      (text.trim().isNotEmpty || attachments.isNotEmpty);
}

class _ComposerLifetime {
  _ComposerLifetime(
    this.client,
    this.connection,
    this.taskId,
    this.targetToken,
  );
  final DesktopClient client;
  final DesktopConnection? connection;
  final String taskId, targetToken;
  final stagedIds = <String>{}, pendingSendIds = <String>{};

  /// 메뉴를 열 때 한 번 받아 둔 skill·명령 목록. 전부 받은 종류만 담고, 글자 입력은 이 목록을 기기에서 거른다
  final catalogs = <String, List<PaneChatSuggestion>>{};

  /// 목록이 상한보다 길거나 구버전 데스크톱이라 일부만 받은 종류. 글자마다 데스크톱에 묻는다
  final partialCatalogKinds = <String>{};
  final loadingCatalogKinds = <String>{};
  bool disposed = false;

  Future<void> cleanup(Iterable<String> ids) async {
    final ownerConnection = connection;
    if (ownerConnection == null) return;
    for (final id in ids.toList()) {
      try {
        await client.removePaneChatAttachment(
          ownerConnection,
          taskId,
          targetToken,
          id,
        );
        stagedIds.remove(id);
      } catch (_) {
        // Cleanup after ownership ends is best effort and cannot update a disposed UI.
      }
    }
  }
}

/// [PaneChatComposerController._update]에서 가져온 초안 기록을 그대로 둔다는 표시
const Object _keepImportedInputDraft = Object();

class PaneChatComposerController extends Notifier<PaneChatComposerState> {
  PaneChatComposerController(this.target);
  final PaneChatComposerTarget target;
  String get ownerKey =>
      '${target.connectionId}:${target.taskId}:${target.paneId}:${target.conversationKey}';
  Timer? _suggestionTimer;

  /// 지금 열려 있는 skill·명령 메뉴와 그 검색어. 파일 제안이거나 메뉴가 닫혀 있으면 null이다
  ({String kind, String query})? _openCatalog;
  int _suggestionEpoch = 0, _localId = 0;
  bool _active = false;
  late _ComposerLifetime _lifetime;
  String? _requestId, _requestSignature;

  @override
  PaneChatComposerState build() {
    final lifetime = _ComposerLifetime(
      ref.read(desktopClientProvider),
      _connection,
      target.taskId,
      _pane?.snapshot.targetToken ?? target.conversationKey,
    );
    _lifetime = lifetime;
    _active = false;
    final intake = ref.read(paneChatAttachmentIntakeProvider);
    ref.keepAlive();
    ref.onCancel(() {
      _active = false;
      _suggestionTimer?.cancel();
      unawaited(intake.setActive(ownerKey, false).catchError((Object _) {}));
    });
    _requestId = null;
    _requestSignature = null;
    final subscription = intake.drops.listen((event) {
      if (_lifetime.disposed ||
          !_active ||
          event.ownerKey != ownerKey ||
          !ref.mounted) {
        return;
      }
      if (event.error != null) {
        _update(error: event.error);
        return;
      }
      addAttachments(event.attachments);
    });
    ref.onDispose(() {
      final lifetime = _lifetime;
      lifetime.disposed = true;
      unawaited(
        lifetime.cleanup(
          lifetime.stagedIds.difference(lifetime.pendingSendIds),
        ),
      );
      _suggestionEpoch++;
      _suggestionTimer?.cancel();
      unawaited(subscription.cancel());
      unawaited(intake.setActive(ownerKey, false).catchError((Object _) {}));
    });
    return const PaneChatComposerState();
  }

  DesktopConnection? get _connection {
    final connection = ref
        .read(connectionControllerProvider)
        .value
        ?.activeConnection;
    return connection?.id == target.connectionId ? connection : null;
  }

  PaneChatState? get _pane => ref
      .read(paneChatProvider((taskId: target.taskId, paneId: target.paneId)))
      .value;
  bool get _ownsTarget =>
      _active &&
      _connection != null &&
      (_pane?.snapshot.conversationKey ?? _pane?.snapshot.targetToken) ==
          target.conversationKey &&
      _pane?.snapshot.targetToken == _lifetime.targetToken;

  void _update({
    String? text,
    List<PaneChatDraftAttachment>? attachments,
    List<PaneChatSuggestion>? suggestions,
    bool? loading,
    bool? sending,
    String? error,
    String? suggestionError,
    Object? importedInputDraft = _keepImportedInputDraft,
  }) {
    state = PaneChatComposerState(
      text: text ?? state.text,
      attachments: attachments ?? state.attachments,
      suggestions: suggestions ?? state.suggestions,
      isLoadingSuggestions: loading ?? state.isLoadingSuggestions,
      isSending: sending ?? state.isSending,
      error: error,
      suggestionError: suggestionError,
      importedInputDraft: identical(importedInputDraft, _keepImportedInputDraft)
          ? state.importedInputDraft
          : importedInputDraft as String?,
    );
  }

  /// 터미널 입력줄의 초안을 비어 있는 입력창에 한 번 넣는다. 같은 초안은 입력창에서 지워도 다시 넣지 않고,
  /// 터미널에서 초안이 사라지면 가져온 기록을 지워 다음 초안을 다시 가져온다
  void importTerminalDraft(String? terminalDraft) {
    if (terminalDraft == null) {
      if (state.importedInputDraft != null) _update(importedInputDraft: null);
      return;
    }
    final isEmpty = state.text.isEmpty && state.attachments.isEmpty;
    if (state.importedInputDraft == terminalDraft ||
        !isEmpty ||
        state.isSending) {
      return;
    }
    _update(text: terminalDraft, importedInputDraft: terminalDraft);
  }

  Future<void> setActive(bool active, {bool attachmentsEnabled = true}) async {
    final lifetime = _lifetime;
    _active = active;
    if (active) _bindTarget();
    if (!active) dismissSuggestions();
    try {
      await ref
          .read(paneChatAttachmentIntakeProvider)
          .setActive(ownerKey, active && attachmentsEnabled);
    } catch (_) {
      if (!lifetime.disposed && active) {
        _update(error: '첨부 입력을 활성화하지 못했습니다. 다시 시도해 주세요.');
      }
    }
  }

  void _bindTarget() {
    final snapshot = _pane?.snapshot;
    final token = snapshot?.targetToken;
    if (token == null ||
        (snapshot?.conversationKey ?? token) != target.conversationKey ||
        token == _lifetime.targetToken ||
        state.isSending) {
      return;
    }
    final previous = _lifetime;
    previous.disposed = true;
    unawaited(
      previous.cleanup(previous.stagedIds.difference(previous.pendingSendIds)),
    );
    _lifetime = _ComposerLifetime(
      previous.client,
      _connection,
      target.taskId,
      token,
    );
    dismissSuggestions();
    _update(
      attachments: [
        for (final attachment in state.attachments)
          PaneChatDraftAttachment(
            localId: attachment.localId,
            file: attachment.file,
          ),
      ],
    );
    if (_active) {
      for (final attachment in state.attachments) {
        unawaited(upload(attachment.localId));
      }
    }
  }

  void edit(String text) {
    if (text != state.text) {
      _update(text: text);
    }
  }

  Future<void> pick(bool photos) => _intake(
    (intake) =>
        photos ? intake.pickPhotos(ownerKey) : intake.pickFiles(ownerKey),
  );
  Future<void> pasteImage() => _intake((intake) async {
    final file = await intake.readClipboardImage(ownerKey);
    if (file == null) throw const FormatException('클립보드에 이미지가 없습니다.');
    return [file];
  });
  Future<void> insertContent(KeyboardInsertedContent content) =>
      _intake((intake) async {
        final file = await intake.readInsertedContent(ownerKey, content);
        return file == null ? [] : [file];
      });

  Future<void> _intake(
    Future<List<PickedPaneChatAttachment>> Function(PaneChatAttachmentIntake)
    read,
  ) async {
    if (!_ownsTarget) return;
    final lifetime = _lifetime;
    try {
      final files = await read(ref.read(paneChatAttachmentIntakeProvider));
      if (!lifetime.disposed && _ownsTarget) addAttachments(files);
    } catch (error) {
      if (!lifetime.disposed && _ownsTarget) {
        _update(error: _intakeErrorMessage(error));
      }
    }
  }

  String _intakeErrorMessage(Object error) => switch (error) {
    FormatException(:final message) => message,
    PlatformException(:final message) => message ?? '파일을 읽지 못했습니다. 다시 시도해 주세요.',
    _ => '파일을 가져오지 못했습니다. 다시 시도해 주세요.',
  };

  void addAttachments(List<PickedPaneChatAttachment> files) {
    if (!_ownsTarget || files.isEmpty) return;
    const supportedImages = {
      'image/png',
      'image/jpeg',
      'image/gif',
      'image/webp',
    };
    if (files.any(
      (file) => file.isImage && !supportedImages.contains(file.mimeType),
    )) {
      _update(
        error: '이 이미지 형식은 지원하지 않습니다. PNG, JPEG, GIF, WebP로 변환한 후 첨부해 주세요.',
      );
      return;
    }
    final capabilities = _pane!.snapshot.composer;
    if (!capabilities.attachments) return;
    if (state.attachments.length + files.length > capabilities.maxAttachments ||
        files.any(
          (file) => file.bytes.length > capabilities.maxAttachmentBytes,
        )) {
      _update(
        error:
            '첨부는 ${capabilities.maxAttachments}개까지, 파일당 ${capabilities.maxAttachmentBytes ~/ (1024 * 1024)}MiB까지 가능합니다.',
      );
      return;
    }
    final added = files
        .map(
          (file) =>
              PaneChatDraftAttachment(localId: '${++_localId}', file: file),
        )
        .toList();
    _update(attachments: [...state.attachments, ...added]);
    for (final item in added) {
      unawaited(upload(item.localId));
    }
  }

  Future<void> upload(String localId) async {
    final lifetime = _lifetime;
    final connection = _connection;
    final item = state.attachments
        .where((a) => a.localId == localId)
        .firstOrNull;
    if (!_ownsTarget ||
        connection == null ||
        item == null ||
        item.isUploading) {
      return;
    }
    void replace(PaneChatDraftAttachment updated) => _update(
      attachments: [
        for (final a in state.attachments)
          if (a.localId == localId) updated else a,
      ],
    );
    replace(
      PaneChatDraftAttachment(
        localId: localId,
        file: item.file,
        isUploading: true,
      ),
    );
    try {
      final id = await lifetime.client.stagePaneChatAttachment(
        connection,
        target.taskId,
        lifetime.targetToken,
        name: item.file.name,
        mimeType: item.file.mimeType,
        bytes: item.file.bytes,
      );
      lifetime.stagedIds.add(id);
      if (lifetime.disposed) {
        await lifetime.cleanup([id]);
        return;
      }
      final exists = state.attachments.any((a) => a.localId == localId);
      if (!exists) {
        await lifetime.cleanup([id]);
        return;
      }
      replace(
        PaneChatDraftAttachment(localId: localId, file: item.file, id: id),
      );
    } catch (error) {
      if (!lifetime.disposed) {
        replace(
          PaneChatDraftAttachment(
            localId: localId,
            file: item.file,
            error: '업로드 실패 · 다시 시도',
          ),
        );
      }
    }
  }

  Future<void> remove(String localId) async {
    final lifetime = _lifetime;
    final item = state.attachments
        .where((a) => a.localId == localId)
        .firstOrNull;
    if (item == null || state.isSending) return;
    _update(
      attachments: state.attachments
          .where((a) => a.localId != localId)
          .toList(),
    );
    final connection = _connection;
    if (item.id == null || connection == null) return;
    try {
      await ref
          .read(desktopClientProvider)
          .removePaneChatAttachment(
            connection,
            target.taskId,
            lifetime.targetToken,
            item.id!,
          );
      lifetime.stagedIds.remove(item.id);
    } catch (_) {
      if (!lifetime.disposed) {
        _update(error: '첨부 정리를 완료하지 못했습니다. 전송에서는 제외했습니다.');
      }
    }
  }

  Future<bool> send() async {
    final importedInputDraft =
        _pane?.snapshot.hasImportedInputDraft(state.importedInputDraft) == true
        ? state.importedInputDraft
        : null;
    if (!_ownsTarget ||
        !state.canSend ||
        _pane?.canSendPrompt(
              state.text,
              importedInputDraft: importedInputDraft,
            ) !=
            true) {
      return false;
    }
    final lifetime = _lifetime;
    final text = state.text;
    final sent = state.attachments;
    final ids = sent.map((a) => a.id!).toList();
    final signature = '$text\u0000${sent.map((a) => a.localId).join(',')}';
    if (_requestSignature != signature) {
      _requestSignature = signature;
      final random = Random.secure();
      _requestId = List.generate(
        24,
        (_) => random.nextInt(256).toRadixString(16).padLeft(2, '0'),
      ).join();
    }
    lifetime.pendingSendIds.addAll(ids);
    // 보낸 문장은 대화 영역에 바로 나타나므로 응답을 기다리지 않고 입력창을 비운다
    _update(text: '', sending: true);
    final accepted = await ref
        .read(
          paneChatProvider((taskId: target.taskId, paneId: target.paneId))
              .notifier,
        )
        .send(
          text,
          attachmentIds: ids,
          requestId: _requestId,
          importedInputDraft: importedInputDraft,
        );
    lifetime.pendingSendIds.removeAll(ids);
    if (lifetime.disposed) {
      await lifetime.cleanup(ids);
      return accepted;
    }
    if (accepted) {
      lifetime.stagedIds.removeAll(ids);
      final sentIds = sent.map((a) => a.localId).toSet();
      _update(
        attachments: state.attachments
            .where((a) => !sentIds.contains(a.localId))
            .toList(),
        sending: false,
        suggestions: [],
      );
      _requestId = null;
      _requestSignature = null;
    } else {
      // 전송하지 못한 문장은 그 사이 새로 쓴 내용 앞에 되돌려 놓는다
      _update(
        text: state.text.isEmpty ? text : '$text\n${state.text}',
        sending: false,
        error: _pane?.actionError == null
            ? '전송하지 못했습니다. 내용을 유지했습니다. 다시 시도해 주세요.'
            : null,
      );
    }
    _bindTarget();
    return accepted;
  }

  void dismissSuggestions() {
    _suggestionEpoch++;
    _suggestionTimer?.cancel();
    _openCatalog = null;
    _update(suggestions: [], loading: false);
  }

  void suggest(String kind, String query) {
    _suggestionTimer?.cancel();
    final epoch = ++_suggestionEpoch;
    if (kind == 'file') {
      _openCatalog = null;
      _askDesktop(kind, query, epoch);
      return;
    }
    final isMenuOpening = _openCatalog?.kind != kind;
    _openCatalog = (kind: kind, query: query);
    _showOpenCatalog();
    final isCatalogUnknown =
        !_lifetime.catalogs.containsKey(kind) &&
        !_lifetime.partialCatalogKinds.contains(kind);
    if (isMenuOpening || isCatalogUnknown) unawaited(_loadCatalog(kind));
  }

  /// 열려 있는 skill·명령 메뉴를 받아 둔 목록으로 채운다. 아직 받지 못했으면 불러오는 중으로 둔다
  void _showOpenCatalog() {
    final open = _openCatalog;
    if (open == null) return;
    final catalog = _lifetime.catalogs[open.kind];
    if (catalog != null) {
      _update(
        suggestions: filterPaneChatSuggestions(catalog, open.query),
        loading: false,
      );
    } else if (_lifetime.partialCatalogKinds.contains(open.kind)) {
      _askDesktop(open.kind, open.query, _suggestionEpoch);
    } else {
      _update(suggestions: [], loading: true);
    }
  }

  Future<void> _loadCatalog(String kind) async {
    final lifetime = _lifetime;
    final connection = _connection;
    if (!_ownsTarget ||
        connection == null ||
        !lifetime.loadingCatalogKinds.add(kind)) {
      return;
    }
    bool showsCatalog() =>
        ref.mounted &&
        identical(lifetime, _lifetime) &&
        _openCatalog?.kind == kind &&
        _ownsTarget;
    try {
      final catalog = await ref
          .read(desktopClientProvider)
          .getPaneChatSuggestions(
            connection,
            target.taskId,
            lifetime.targetToken,
            kind,
            '',
            limit: maxPaneChatCatalogSuggestions,
          );
      if (catalog.isTruncated) {
        lifetime.catalogs.remove(kind);
        lifetime.partialCatalogKinds.add(kind);
      } else {
        lifetime.partialCatalogKinds.remove(kind);
        lifetime.catalogs[kind] = catalog.items;
      }
      if (showsCatalog()) _showOpenCatalog();
    } catch (_) {
      // 다시 받는 데 실패해도 이미 받아 둔 목록이 있으면 그대로 보여 준다.
      final hasRememberedCatalog =
          lifetime.catalogs.containsKey(kind) ||
          lifetime.partialCatalogKinds.contains(kind);
      if (!hasRememberedCatalog && showsCatalog()) _showSuggestionFailure();
    } finally {
      lifetime.loadingCatalogKinds.remove(kind);
    }
  }

  /// 입력이 잠깐 멈춘 뒤에 이 검색어에 맞는 제안을 데스크톱에 묻는다
  void _askDesktop(String kind, String query, int epoch) {
    _suggestionTimer?.cancel();
    _update(suggestions: [], loading: true);
    _suggestionTimer = Timer(const Duration(milliseconds: 180), () async {
      final connection = _connection;
      if (!_ownsTarget || connection == null) return;
      try {
        final matches = await ref
            .read(desktopClientProvider)
            .getPaneChatSuggestions(
              connection,
              target.taskId,
              _lifetime.targetToken,
              kind,
              query,
            );
        if (ref.mounted && epoch == _suggestionEpoch && _ownsTarget) {
          _update(suggestions: matches.items, loading: false);
        }
      } catch (_) {
        if (ref.mounted && epoch == _suggestionEpoch && _ownsTarget) {
          _showSuggestionFailure();
        }
      }
    });
  }

  void _showSuggestionFailure() {
    _update(
      suggestions: [],
      loading: false,
      suggestionError: '추천을 불러오지 못했습니다. 다시 입력해 주세요.',
    );
  }
}
