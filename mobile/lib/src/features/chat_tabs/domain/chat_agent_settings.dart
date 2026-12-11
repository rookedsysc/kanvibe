import 'chat_tab.dart';

/// 채팅 탭의 에이전트 설정. 비어 있는 값은 데스크탑 CLI의 기본값을 따른다
class ChatAgentSettings {
  const ChatAgentSettings({
    this.model,
    this.effort,
    this.mode,
    this.isFast = false,
    this.isUltracode = false,
  });

  /// Claude는 별칭(`opus`), Codex는 slug(`gpt-6.2-sol`)
  final String? model;

  /// 사고 강도(`low`~`max`)
  final String? effort;

  /// 권한 모드 ID(Claude `plan`·`bypassPermissions`, Codex `auto`·`full-access` 등)
  final String? mode;
  final bool isFast;
  final bool isUltracode;

  factory ChatAgentSettings.fromJson(Map<String, dynamic> value) =>
      ChatAgentSettings(
        model: value['model'] as String?,
        effort: value['effort'] as String?,
        mode: value['mode'] as String?,
        isFast: value['isFast'] == true,
        isUltracode: value['isUltracode'] == true,
      );

  Map<String, Object?> toJson() => {
    'model': model,
    'effort': effort,
    'mode': mode,
    'isFast': isFast,
    'isUltracode': isUltracode,
  };

  ChatAgentSettings copyWith({
    String? Function()? model,
    String? Function()? effort,
    String? Function()? mode,
    bool? isFast,
    bool? isUltracode,
  }) => ChatAgentSettings(
    model: model == null ? this.model : model(),
    effort: effort == null ? this.effort : effort(),
    mode: mode == null ? this.mode : mode(),
    isFast: isFast ?? this.isFast,
    isUltracode: isUltracode ?? this.isUltracode,
  );
}

/// 사고 강도 슬라이더의 한 칸
typedef ChatEffortLevel = ({String id, String label});

/// 모델 목록의 한 줄
class ChatAgentModel {
  const ChatAgentModel({
    required this.id,
    required this.label,
    required this.description,
    required this.effortLevels,
    required this.supportsFast,
    required this.supportsUltracode,
    this.defaultEffort,
  });

  final String id;
  final String label;
  final String description;

  /// 낮은 단계부터. 비어 있으면 사고 강도를 고를 수 없다
  final List<ChatEffortLevel> effortLevels;

  /// 사고 강도를 고르지 않았을 때 CLI가 쓰는 단계. 알 수 없으면 null이다
  final String? defaultEffort;
  final bool supportsFast;
  final bool supportsUltracode;

  factory ChatAgentModel.fromJson(Map<String, dynamic> value) => ChatAgentModel(
    id: value['id'] as String? ?? '',
    label: value['label'] as String? ?? '',
    description: value['description'] as String? ?? '',
    effortLevels: [
      for (final level in value['effortLevels'] as List<dynamic>? ?? [])
        (
          id: (level as Map<String, dynamic>)['id'] as String? ?? '',
          label: level['label'] as String? ?? '',
        ),
    ],
    defaultEffort: value['defaultEffort'] as String?,
    supportsFast: value['supportsFast'] == true,
    supportsUltracode: value['supportsUltracode'] == true,
  );
}

/// 권한 모드 한 줄. 위험한 모드는 경고 색으로 그린다
class ChatAgentMode {
  const ChatAgentMode({
    required this.id,
    required this.label,
    required this.description,
    required this.isDangerous,
  });

  final String id;
  final String label;
  final String description;
  final bool isDangerous;

  factory ChatAgentMode.fromJson(Map<String, dynamic> value) => ChatAgentMode(
    id: value['id'] as String? ?? '',
    label: value['label'] as String? ?? '',
    description: value['description'] as String? ?? '',
    isDangerous: value['isDangerous'] == true,
  );
}

/// CLI 하나의 고를 수 있는 모델과 권한 모드
class ChatAgentCatalog {
  const ChatAgentCatalog({
    required this.provider,
    required this.models,
    required this.modes,
  });

  final ChatTabProvider provider;
  final List<ChatAgentModel> models;
  final List<ChatAgentMode> modes;

  factory ChatAgentCatalog.fromJson(Map<String, dynamic> value) =>
      ChatAgentCatalog(
        provider: ChatTabProvider.fromJson(value['provider']),
        models: [
          for (final model in value['models'] as List<dynamic>? ?? [])
            ChatAgentModel.fromJson(model as Map<String, dynamic>),
        ],
        modes: [
          for (final mode in value['modes'] as List<dynamic>? ?? [])
            ChatAgentMode.fromJson(mode as Map<String, dynamic>),
        ],
      );
}

/// 설정 시트가 그리는 값. 첫 메시지 전에는 다른 CLI의 모델을 골라 CLI를 바꿀 수 있어 두 CLI의 목록을 함께 받는다
class ChatAgentSettingsState {
  const ChatAgentSettingsState({
    required this.provider,
    required this.settings,
    required this.canChangeProvider,
    required this.catalogs,
  });

  final ChatTabProvider provider;
  final ChatAgentSettings settings;
  final bool canChangeProvider;
  final List<ChatAgentCatalog> catalogs;

  factory ChatAgentSettingsState.fromJson(Map<String, dynamic> value) =>
      ChatAgentSettingsState(
        provider: ChatTabProvider.fromJson(value['provider']),
        settings: ChatAgentSettings.fromJson(
          value['settings'] as Map<String, dynamic>? ?? const {},
        ),
        canChangeProvider: value['canChangeProvider'] == true,
        catalogs: [
          for (final catalog in value['catalogs'] as List<dynamic>? ?? [])
            ChatAgentCatalog.fromJson(catalog as Map<String, dynamic>),
        ],
      );

  ChatAgentCatalog? get currentCatalog =>
      catalogs.where((catalog) => catalog.provider == provider).firstOrNull;

  ChatAgentModel? get currentModel {
    final model = settings.model;
    if (model == null) return null;
    return currentCatalog?.models.where((item) => item.id == model).firstOrNull;
  }

  /// 고른 모델의 사고 강도 단계. 모델을 고르지 않았으면 CLI 기본 모델을 몰라 목록 모델들이 받는 단계를 모두 보인다
  List<ChatEffortLevel> get effortLevels {
    final model = currentModel;
    if (model != null) return model.effortLevels;
    final levels = <ChatEffortLevel>[];
    for (final candidate
        in currentCatalog?.models ?? const <ChatAgentModel>[]) {
      for (final level in candidate.effortLevels) {
        if (!levels.any((known) => known.id == level.id)) levels.add(level);
      }
    }
    return levels;
  }

  /// Fast·Ultracode를 보일지. 모델을 고르지 않았으면 목록의 어느 모델이든 받으면 보인다
  bool supports(bool Function(ChatAgentModel model) isSupported) {
    final model = currentModel;
    if (model != null) return isSupported(model);
    return currentCatalog?.models.any(isSupported) ?? false;
  }
}
