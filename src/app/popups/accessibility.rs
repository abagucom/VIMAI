use super::super::types::{AccessibilityHelpPopup, VimaiApp};

impl VimaiApp {
    pub fn show_accessibility_help(&mut self) {
        self.accessibility_help_popup = AccessibilityHelpPopup {
            is_visible: true,
            scroll_offset: 0,
        };
        self.announce("Opened Accessibility and WCAG Help Guide. Use Up/Down or PageUp/PageDown to scroll, Esc to close.");
    }

    pub fn close_accessibility_help(&mut self) {
        self.accessibility_help_popup.is_visible = false;
        self.accessibility_help_popup.scroll_offset = 0;
        self.announce("Closed Accessibility Help Guide.");
    }

    pub fn toggle_accessibility_help(&mut self) {
        if self.accessibility_help_popup.is_visible {
            self.close_accessibility_help();
        } else {
            self.show_accessibility_help();
        }
    }

    pub fn scroll_accessibility_help(&mut self, delta: i32) {
        let lines_count = self.build_accessibility_help_lines().len();
        let visible_h = self.accessibility_help_visible_height.get().max(1);
        let max_scroll = lines_count.saturating_sub(visible_h);
        if delta < 0 {
            self.accessibility_help_popup.scroll_offset = self
                .accessibility_help_popup
                .scroll_offset
                .saturating_sub((-delta) as usize);
        } else {
            self.accessibility_help_popup.scroll_offset =
                (self.accessibility_help_popup.scroll_offset + delta as usize).min(max_scroll);
        }
    }

    pub fn scroll_shortcut_help(&mut self, delta: i32) {
        let lines_count = Self::build_shortcut_help_lines(&self.config).len();
        let visible_h = self.help_visible_height.get().max(1);
        let max_scroll = lines_count.saturating_sub(visible_h);
        if delta < 0 {
            self.help_scroll_offset = self
                .help_scroll_offset
                .saturating_sub((-delta) as usize);
        } else {
            self.help_scroll_offset =
                (self.help_scroll_offset + delta as usize).min(max_scroll);
        }
    }

    pub fn build_accessibility_help_lines(&self) -> Vec<String> {
        let base = &self.config.shortcuts.base_shortcut;
        let hc_status = if self.config.accessibility.high_contrast { "ON" } else { "OFF" };
        let sr_status = if self.config.accessibility.screen_reader_mode { "ON" } else { "OFF" };
        let rm_status = if self.config.accessibility.reduced_motion { "ON" } else { "OFF" };
        let a11y_status = if self.config.accessibility.enabled { "ON" } else { "OFF" };

        vec![
            "=== VIMAI ACCESSIBILITY & WCAG 2.1/2.2 GUIDE ===".to_string(),
            format!(
                "Status: [Accessibility: {}] [High-Contrast: {}] [Screen-Reader: {}] [Reduced-Motion: {}]",
                a11y_status, hc_status, sr_status, rm_status
            ),
            "────────────────────────────────────────────────────────────────────────".to_string(),
            "".to_string(),
            "1. PERCEIVABLE (WCAG Principle 1):".to_string(),
            "  • High-Contrast Mode (WCAG 1.4.3 / 1.4.6): WCAG AAA compliant (>= 7:1 ratio,".to_string(),
            format!("    bright yellow focus, pure white on black across panels, modals, canvas). Toggle: {}+f2.", base),
            "  • Non-Color Information (WCAG 1.4.1): Every state has explicit textual".to_string(),
            "    indicators: [*] Focused Pane, [SELECTED], [PENDING], [DELETED], [STAGED], [DIFF].".to_string(),
            "  • Screen-Reader Optimization (WCAG 1.3): Clean plain/top headers, semantic ARIA roles".to_string(),
            format!("    ([LANDMARK], [DIALOG], [BUTTON], [CARD]), no dot-grid clutter. Toggle: {}+f3.", base),
            "  • Auditory Alerts & Terminal Notifications: Terminal bell (\\x07) & OSC 9/777".to_string(),
            "    plus a visible WCAG 4.1.3 Live Status Region ([STATUS]/[ALERT]).".to_string(),
            "".to_string(),
            "2. OPERABLE (WCAG Principle 2):".to_string(),
            "  • 100% Keyboard Accessible (WCAG 2.1.1): Every panel, view, button, canvas card, and".to_string(),
            "    popup (with Home/End/PageUp/PageDown) is fully operable by keyboard.".to_string(),
            "  • Zero Keyboard Traps (WCAG 2.1.2): Every modal popup and pending key chord is".to_string(),
            "    instantly dismissible with Escape.".to_string(),
            "  • Bypass Blocks (WCAG 2.4.1): Press F6 to jump directly to Main Content / landmarks.".to_string(),
            "  • Visible Focus (WCAG 2.4.7) & Focus Appearance (2.4.11): Active pane has thick high-visibility border.".to_string(),
            format!("  • Reduced Motion (WCAG 2.2.2 / 2.3.3): Pause animated flow pulses via {}+f4.", base),
            "  • No Time Limits (WCAG 2.2.1): Messages and popups never auto-expire without input.".to_string(),
            "".to_string(),
            "3. UNDERSTANDABLE (WCAG Principle 3):".to_string(),
            "  • Predictable Navigation (WCAG 3.2): Tab / Shift+Tab cycles panels in a logical,".to_string(),
            "    predictable order (Navigation -> Sidebar -> Editor -> Terminal).".to_string(),
            "  • Input Assistance (WCAG 3.3): Live chord hints, filtered clamping & error alerts.".to_string(),
            "".to_string(),
            "4. ROBUST (WCAG Principle 4):".to_string(),
            "  • Pure UTF-8 encoding, standard VT100 / ANSI escape sequences, POSIX terminal support,".to_string(),
            "    compatible with Orca (Linux), VoiceOver (macOS), and NVDA/JAWS (Windows).".to_string(),
            "".to_string(),
            "KEYBOARD NAVIGATION REFERENCE:".to_string(),
            format!("  F1 / {}+?          : Toggle this Accessibility & WCAG Help Guide", base),
            format!("  {}+f1              : Toggle Accessibility Mode (Live Region & Roles)", base),
            format!("  {}+f2              : Toggle High-Contrast (WCAG AAA Mode)", base),
            format!("  {}+f3              : Toggle Screen-Reader Optimized Mode", base),
            format!("  {}+f4              : Toggle Reduced-Motion Mode (Pause Animations)", base),
            "  F6                 : Skip to Main Content / Cycle Major Landmarks".to_string(),
            "  Tab                : Focus Next Panel (Navigation -> Sidebar -> Editor -> Terminal)".to_string(),
            "  Shift+Tab          : Focus Previous Panel".to_string(),
            format!("  Ctrl+W / {}+w      : Close Active Pane", base),
            format!("  {}+v / {}+h        : Split Pane Vertically / Horizontally", base, base),
            format!("  {}+t               : New Tab in Editor", base),
            format!("  {}+z               : Expand / Collapse Focused Pane or Sidebar", base),
            format!("  {}+m               : Toggle Shortcuts Reference Guide", base),
            format!("  {}+] / {}+[        : Next / Previous Tab in Editor", base, base),
            "  Ctrl+O             : Open File Modal".to_string(),
            "  Ctrl+K Ctrl+O      : Open Folder Modal (Two-Key Chord)".to_string(),
            "  Ctrl+S             : Save File in Editor".to_string(),
            format!("  Ctrl+Shift+P / {}+p: Open Command Palette", base),
            "  Ctrl+Shift+E       : Open File Explorer".to_string(),
            "  Ctrl+Shift+F       : Open Code Search".to_string(),
            "  Ctrl+Shift+A       : Open AI Coder (Copilot)".to_string(),
            "  F2                 : Rename Selected File or Directory".to_string(),
            "  Esc                : Dismiss Popup / Cancel Chord / Exit Edit Mode".to_string(),
            "".to_string(),
            "Press Esc or Enter to close this guide.".to_string(),
        ]
    }
}
