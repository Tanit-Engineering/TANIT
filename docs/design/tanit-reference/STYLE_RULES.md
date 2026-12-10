# TANIT Typography, Style & Layout Rules

This document outlines the strict typography, spacing, component radii, and visual styling rules derived from the TANIT reference specification.

---

## 📐 Typography Hierarchy

| Component / Element | Font Family | Size | Weight | Color | Spacing / Details |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Welcome Main Title (`h1`)** | Inter | 36px | 700 (Bold) | `textPrimary` | 8px bottom margin |
| **Welcome Subtitle (`p`)** | Inter | 16px | 400 (Regular) | `textSecondary` | Subheading description |
| **Brand Logo Text** | Inter | 20px | 700 (Bold) | `textPrimary` | 1px letter spacing |
| **Primary Card Title (`h3`)** | Inter | 18px | 600 (SemiBold) | `textPrimary` | 4px bottom margin |
| **Primary Card Description (`p`)** | Inter | 13px | 400 (Regular) | `textSecondary` | 1.4 line-height |
| **Secondary Action Button** | Inter | 14px | 500 (Medium) | `textPrimary` | 16px 24px padding, 12px gap |
| **Panel Header (`h4`)** | Inter | 12px | 700 (Bold) | `textMuted` | Uppercase, 0.5px letter spacing |
| **File Item Name** | Inter | 14px | 500 (Medium) | `textPrimary` | 10px row padding |
| **File Item Timestamp** | Inter | 12px | 400 (Regular) | `textMuted` | Right-aligned |
| **LIVE Badge Text** | Inter | 10px | 700 (Bold) | `accent` | 2px 8px padding |
| **Changelog Version** | Inter | 11px | 700 (Bold) | `accent` / `textMuted` | 4px bottom margin |
| **Changelog Text** | Inter | 13px | 400 (Regular) | `textPrimary` | Main release body |
| **Changelog Date & Contributors**| Inter | 11px | 400 (Regular) | `textMuted` | Contributor names & release date |
| **Example Card Title (`h5`)** | Inter | 14px | 600 (SemiBold) | `textPrimary` | 8px card gap |
| **Example Card Description (`p`)**| Inter | 12px | 400 (Regular) | `textSecondary` | Card summary |
| **Example Badge Text** | Inter | 10px | 700 (Bold) | Dynamic (`secondary`, `warning`, `info`) | 2px 8px padding |

---

## 🔲 Corner Radii Rules

- **Small (`--radius-sm`)**: `6.0px` (used for utility buttons, file items, badges, indicators)
- **Medium (`--radius-md`)**: `10.0px` (used for secondary buttons, example cards, icon containers)
- **Large (`--radius-lg`)**: `14.0px` (used for primary workspace cards, bottom panels)
- **Extra Large (`--radius-xl`)**: `20.0px` (used for utility bar pill container)

---

## ⚡ Motion & Animation Rules

- **Hover Transition**: `200ms` (`0.2s`) smooth cubic-bezier / ease animation.
- **Hover Elevation Shifts**:
  - Primary Workspace Cards: `-4.0px` vertical Y translate shift + 4px top accent indicator bar.
  - Secondary Action Buttons: `-2.0px` vertical Y translate shift.
  - Built-in Example Cards: `-2.0px` vertical Y translate shift + border highlight.
- **Pulsing LIVE Dot**: `1.5s` infinite loop pulse animation (scaling 0.95 -> 1.0 with fading alpha outer ring).

---

## 📱 Responsive Layout Breakpoints

- **Desktop Large (`width >= 800px`)**: Full 3-column primary card grid, 2-column bottom panels, 3-column example cards.
- **Tablet / Medium (`550px <= width < 800px`)**: 2-column card grid, 1-column bottom panel stack.
- **Mobile / Narrow (`width < 550px`)**: 1-column vertical card stack, 1-column button stack, condensed utility toolbar.
