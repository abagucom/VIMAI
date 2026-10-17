/**
 * Terminal theme and styles.
 * Separates "CSS" equivalent tokens from logic.
 */
const SIDEBAR_LABEL_FG = 'black';
const SIDEBAR_LABEL_BG = 'cyan';
const SIDEBAR_BORDER_FG = 'cyan';
const SIDEBAR_FG = 'white';
const SIDEBAR_BG = 'black';
const SIDEBAR_SELECTED_FG = 'black';
const SIDEBAR_SELECTED_BG = 'yellow';
const SIDEBAR_SCROLLBAR_BG = 'cyan';
const CONTENT_LABEL_FG = 'black';
const CONTENT_LABEL_BG = 'green';
const CONTENT_BORDER_FG = 'green';
const CONTENT_FG = 'white';
const CONTENT_BG = 'black';
const CONTENT_SCROLLBAR_BG = 'green';
const STATUS_FG = 'black';
const STATUS_BG = 'white';
const HELP_LABEL_FG = 'black';
const HELP_LABEL_BG = 'magenta';
const HELP_BORDER_FG = 'magenta';
const HELP_FG = 'white';
const HELP_BG = 'black';
const HELP_SCROLLBAR_BG = 'magenta';
const SIDEBAR_NAV_BORDER_FG = 'grey';
const SIDEBAR_NAV_FG = 'grey';
const SIDEBAR_NAV_BG = 'black';
const SIDEBAR_NAV_SELECTED_FG = 'white';
const SIDEBAR_NAV_SELECTED_BG = 'black';
const SIDEBAR_NAV_LABEL_FG = 'black';
const SIDEBAR_NAV_LABEL_BG = 'grey';

export const theme = {
  sidebar: {
    width: '25%',
    height: '100%',
    border: { type: 'line' },
    scrollbar: { ch: ' ', inverse: true },
    style: {
      fg: SIDEBAR_FG,
      bg: SIDEBAR_BG,
      border: { fg: SIDEBAR_BORDER_FG },
      item: {
        fg: SIDEBAR_FG,
        bg: SIDEBAR_BG,
      },
      selected: {
        fg: SIDEBAR_SELECTED_FG,
        bg: SIDEBAR_SELECTED_BG,
        bold: true,
      },
      label: {
        fg: SIDEBAR_LABEL_FG,
        bg: SIDEBAR_LABEL_BG,
        bold: true,
      },
      scrollbar: {
        bg: SIDEBAR_SCROLLBAR_BG,
      },
    }
  },
  sidebarNav: {
    width: 6,
    height: '100%',
    border: { type: 'line' },
    scrollbar: { ch: ' ', inverse: true },
    style: {
      fg: SIDEBAR_NAV_FG,
      bg: SIDEBAR_NAV_BG,
      border: { fg: SIDEBAR_NAV_BORDER_FG },
      item: {
        fg: SIDEBAR_NAV_FG,
        bg: SIDEBAR_NAV_BG,
      },
      selected: {
        fg: SIDEBAR_NAV_SELECTED_FG,
        bg: SIDEBAR_NAV_SELECTED_BG,
        bold: true,
      },
      label: {
        fg: SIDEBAR_NAV_LABEL_FG,
        bg: SIDEBAR_NAV_LABEL_BG,
        bold: true,
      },
      scrollbar: {
        bg: 'grey',
      },
    }
  },
  mainContent: {
    left: '25%',
    width: '75%',
    height: '100%',
    border: { type: 'line' },
    scrollbar: { ch: ' ', inverse: true },
    style: {
      fg: CONTENT_FG,
      bg: CONTENT_BG,
      border: { fg: CONTENT_BORDER_FG },
      label: {
        fg: CONTENT_LABEL_FG,
        bg: CONTENT_LABEL_BG,
        bold: true,
      },
      scrollbar: {
        bg: CONTENT_SCROLLBAR_BG,
      },
    }
  },
  statusBar: {
    style: {
      fg: STATUS_FG,
      bg: STATUS_BG,
      bold: true,
    },
  },
  helpBox: {
    border: { type: 'line' },
    scrollbar: { ch: ' ', inverse: true },
    style: {
      fg: HELP_FG,
      bg: HELP_BG,
      border: { fg: HELP_BORDER_FG },
      label: {
        fg: HELP_LABEL_FG,
        bg: HELP_LABEL_BG,
        bold: true,
      },
      scrollbar: {
        bg: HELP_SCROLLBAR_BG,
      },
    },
  },
};
