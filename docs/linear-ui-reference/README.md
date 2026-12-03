# Linear UI implementation references

This is a design-only reference based on `perf/rust-gpui`. Each named HTML snapshot includes the actual rendered DOM, visual state, CSS and icons. Download a snapshot and open it directly in a browser. Use the PNG beside it for a 1:1 overlay. Fixture text is localized Korean.

| Work area | States and dimensions |
| --- | --- |
| Unify navigation and shell overlays | [HTML and PNG files](reference/shell/) |
| Unify ordered filters and multi-key sorting | [HTML and PNG files](reference/filters/) |
| Rebuild Kanban cards and keyboard navigation | [HTML and PNG files](reference/kanban/) |
| Split mobile List and keep desktop panes adjacent | [HTML and PNG files](reference/list/) |
| Unify the task dock and pane terminal | [HTML and PNG files](reference/dock/) |
| Share rich pane chat and history transcripts | [HTML and PNG files](reference/chat/) |
| Render Agent Sessions as a live hierarchy | [HTML and PNG files](reference/sessions/) |
| Center keyboard focus and profile Agent Sessions | [HTML and PNG files](reference/camera/) |
| Reorganize settings and secondary navigation | [HTML and PNG files](reference/settings/) |
| Inventory and record keyboard shortcuts | [HTML and PNG files](reference/shortcuts/) |
| Redesign project and desktop management | [HTML and PNG files](reference/projects/) |
| Show provider quotas in accounts and usage | [HTML and PNG files](reference/usage/) |

## Comparing a native build

- Desktop uses 1440 × 900 logical content pixels and mobile uses 390 × 844. Use the same viewport, Korean locale, dark theme, fixture data, typefaces, device scale and content insets. Mobile images describe Flutter implementation work. OS chrome belongs outside the reference bounds.
- Selected compact states also have 320 × 568 HTML and PNG baselines in their corresponding folders. Each JSON file records the source route, DOM selector and unrounded viewport coordinates. Match the HTML geometry at logical-pixel precision. Use platform type rasterization notes for isolated differences and attach a 1:1 overlay.
- The camera snapshots show the requested keyboard center target, including a nested subagent. Use native clients to verify interactive parity and measure streaming performance. The HTML uses sample activity.
- For the interactive fixture, run `python3 -m http.server --directory docs/linear-ui-reference` from the checked-out repository and open `/linear/#board`. No backend or account is required.
