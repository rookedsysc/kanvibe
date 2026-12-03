import 'dart:convert';

import 'package:flutter_secure_storage/flutter_secure_storage.dart';

class BoardProjectFilterStore {
  BoardProjectFilterStore({FlutterSecureStorage? storage})
    : _storage = storage ?? const FlutterSecureStorage();

  final FlutterSecureStorage _storage;

  String _key(String connectionId) =>
      'kanvibe_board_project_filter_v1:$connectionId';

  Future<Set<String>?> read(String connectionId) async {
    final raw = await _storage.read(key: _key(connectionId));
    if (raw == null) return null;
    try {
      final value = jsonDecode(raw);
      // Legacy lists used an empty selection for an unrestricted board.
      if (value is List && value.isEmpty) return null;
      final decoded = value is Map ? value['selected'] : value;
      if (decoded is! List || decoded.any((id) => id is! String)) {
        return null;
      }
      return Set.unmodifiable(decoded.cast<String>());
    } on FormatException {
      return null;
    }
  }

  Future<void> write(String connectionId, Set<String>? projectIds) =>
      _storage.write(
        key: _key(connectionId),
        value: jsonEncode({'selected': projectIds?.toList()}),
      );
}
