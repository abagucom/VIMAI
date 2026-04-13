/**
 * Terminal theme and styles.
 * Separates "CSS" equivalent tokens from logic.
 */
export const theme = {
  colors: {
    bg: '#1a1b26',
    fg: '#a9b1d6',
    border: '#7aa2f7',
    active: '#bb9af7',
    error: '#f7768e',
  },
  sidebar: {
    width: '25%',
    height: '100%',
    border: { type: 'line', fg: '#7aa2f7' },
    style: {
      fg: '#a9b1d6',
      bg: '#1a1b26',
      item: {
        fg: '#a9b1d6',
        bg: '#1a1b26',
      },
      selected: {
        fg: '#a9b1d6',
        bg: '#1a1b26',
        bold: false,
      },
      focus: {
        fg: '#a9b1d6',
        bg: '#1a1b26',
      },
      hover: {
        fg: '#a9b1d6',
        bg: '#1a1b26',
      },
      label: { fg: '#7aa2f7', bold: true }
    }
  },
  mainContent: {
    left: '25%',
    width: '75%',
    height: '100%',
    border: { type: 'line', fg: '#414868' },
    style: {
      bg: '#1a1b26'
    },
    label: { fg: '#bb9af7' }
  },
  statusBar: {
    style: {
      fg: '#1a1b26',
      bg: '#7aa2f7',
      bold: true,
    },
  }
};
