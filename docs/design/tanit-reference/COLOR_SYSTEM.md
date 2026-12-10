# TANIT Color System & UI Guidelines

This document defines the official design system, color palette, and UI rules for TANIT.

---

## 🎨 Color Palette Specifications

### Light Theme (GitHub Light System)

- **info**: `#0969DA` (TANIT Info) — Informational states — tips, neutral notifications
- **error**: `#CF222E` (TANIT Error) — Error states — validation errors, destructive actions
- **accent**: `#2EA043` (TANIT Green) — Eye-catching highlights — badges, icons, special elements
- **border**: `#D0D7DE` (TANIT Border) — Subtle dividers and container borders
- **primary**: `#24292E` (TANIT Dark) — Main brand color — CTAs, active states, key UI elements
- **success**: `#2EA043` (TANIT Success) — Positive states — confirmations, success messages
- **surface**: `#F6F8FA` (TANIT Surface) — Card/container backgrounds — slightly offset from page bg
- **warning**: `#BF8700` (TANIT Warning) — Caution states — warnings, pending actions
- **secondary**: `#0969DA` (TANIT Blue) — Supporting brand color — secondary buttons, highlights
- **textMuted**: `#8C959F` (TANIT Muted) — Captions, hints, timestamps — lower contrast
- **background**: `#FFFFFF` (TANIT White) — Page background
- **textPrimary**: `#1F2328` (TANIT Text) — Main body text — highest contrast
- **textSecondary**: `#656D76` (TANIT Secondary) — Secondary text — subheadings, descriptions

### Dark Theme (TANIT Dark System)

- **info**: `#58A6FF`
- **error**: `#F85149`
- **accent**: `#2EA043`
- **border**: `#30363D`
- **primary**: `#C9D1D9`
- **success**: `#2EA043`
- **surface**: `#161B22`
- **warning**: `#D29922`
- **secondary**: `#58A6FF`
- **textMuted**: `#8B949E`
- **background**: `#0D1117`
- **textPrimary**: `#C9D1D9`
- **textSecondary**: `#8B949E`

---

## 📋 CSS Variables Reference

```css
:root[data-theme="light"] {
  --info: #0969DA;
  --error: #CF222E;
  --accent: #2EA043;
  --border: #D0D7DE;
  --primary: #24292E;
  --success: #2EA043;
  --surface: #F6F8FA;
  --warning: #BF8700;
  --secondary: #0969DA;
  --text-muted: #8C959F;
  --background: #FFFFFF;
  --text-primary: #1F2328;
  --text-secondary: #656D76;
}

:root[data-theme="dark"] {
  --info: #58A6FF;
  --error: #F85149;
  --accent: #2EA043;
  --border: #30363D;
  --primary: #C9D1D9;
  --success: #2EA043;
  --surface: #161B22;
  --warning: #D29922;
  --secondary: #58A6FF;
  --text-muted: #8B949E;
  --background: #0D1117;
  --text-primary: #C9D1D9;
  --text-secondary: #8B949E;
}
```

---

## 📜 Strict Design Rules

1. **Never mix colors outside this system.**
2. **Maintain WCAG AA contrast for all text on backgrounds.**
3. **Use semantic colors (`success`, `warning`, `error`, `info`) only for their intended purpose.**
4. **Primary is for main actions, secondary for supporting actions.**
5. **Use surface for elevated containers, background for the page.**
