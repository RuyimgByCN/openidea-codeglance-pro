## 0.3.0
- 升级至 OpenIDEA Plugin API 1.26（`engines.openidea = "^1.26"`）。
- 接入 `appearance` API，提供随主题自适应的默认视口颜色。
- 新增 `CodeGlance Pro: Toggle Region Jump Labels` 浮层命令（`set_font_labels`），支持切换区域快速跳转标签。

## 0.2.2
- 适配 OpenIDEA `#9865` 控件主题令牌（`.hud-btn` 保留 `--openidea-bg-elevated` 不透明背景，`.lens-ln` 接入 `--openidea-fg-faint`）。

## 0.2.1
- 基于 OpenIDEA `v0.1.58`（`engines.openidea = "^1.21"`）构建。
- 接入 `editor.visible_lines()`，将编辑器精确可见行范围实时同步至缩略图视口指示框。

## 0.2.0
- 升级至 OpenIDEA Plugin API 1.21（`engines.openidea = "^1.21"`）。
- 新增宽屏悬浮 **Hover Code Lens**（基于 `[[contributes.overlays]]`），悬停时自动切换右上/右下锚点并自适应高度（支持切回 `docked` 内嵌模式）。
- 新增状态栏图标及快捷菜单（切换缩略图、Clean Mode、代码透镜、打开设置），并在缩略图右上角增加直达设置按钮。
- 设置页全面接入 API 1.21 分段选择器、滑动条、取色器与条件显隐（`when`）。
- 补全权限说明（`[capabilities.reasons]`）与中英文简介/更新日志。

## 0.1.0
- 首次发布：语法/语义缩略图、内嵌悬停代码透镜、区域注释标记、Clean Mode 与多色板、折叠与软换行同步、VCS/问题/选区标记及快捷切换。
