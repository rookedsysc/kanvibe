import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';

import '../../../../common/constants/app_colors.dart';

extension SessionGraphTransform on Matrix4 {
  /// Scale of the scene's X axis in the viewport plane. Z stays irrelevant
  /// when the two-dimensional camera zooms below 100 percent.
  double get planarScale =>
      math.sqrt(storage[0] * storage[0] + storage[1] * storage[1]);
}

/// The canvas backdrop follows the same camera as the tree and repaints independently of feed rows.
class SessionGrid extends StatelessWidget {
  const SessionGrid({required this.camera, required this.child, super.key});
  final TransformationController camera;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final muted =
        Theme.of(context).extension<AppPalette>()?.textMuted ??
        Theme.of(context).colorScheme.onSurfaceVariant;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: Theme.of(context).scaffoldBackgroundColor,
      ),
      child: Stack(
        fit: StackFit.expand,
        children: [
          ExcludeSemantics(
            child: RepaintBoundary(
              child: CustomPaint(
                painter: _Dots(camera, muted.withValues(alpha: .28)),
              ),
            ),
          ),
          child,
          const Positioned.fill(child: IgnorePointer(child: _Frame())),
        ],
      ),
    );
  }
}

class _Frame extends StatelessWidget {
  const _Frame();
  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      border: Border.all(color: Theme.of(context).dividerColor),
      borderRadius: const BorderRadius.vertical(top: Radius.circular(7)),
    ),
  );
}

class _Dots extends CustomPainter {
  _Dots(this.camera, this.color) : super(repaint: camera);
  final TransformationController camera;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final transform = camera.value;
    final spacing = math.max(7.0, 20 * transform.planarScale);
    final x = (transform.storage[12] + spacing / 2) % spacing;
    final y = (transform.storage[13] + spacing / 2) % spacing;
    final columns = math.max(0, ((size.width - x + 1) / spacing).ceil());
    final rows = math.max(0, ((size.height - y + 1) / spacing).ceil());
    final positions = Float32List(columns * rows * 2);
    var index = 0;
    for (var row = 0; row < rows; row++) {
      for (var column = 0; column < columns; column++) {
        positions[index++] = x + column * spacing;
        positions[index++] = y + row * spacing;
      }
    }
    canvas.drawRawPoints(
      ui.PointMode.points,
      positions,
      Paint()
        ..color = color
        ..strokeWidth = 1.86
        ..strokeCap = StrokeCap.round,
    );
  }

  @override
  bool shouldRepaint(_Dots oldDelegate) =>
      camera != oldDelegate.camera || color != oldDelegate.color;
}
