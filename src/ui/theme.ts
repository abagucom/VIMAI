/**
 * Terminal theme and styles.
 * Separates "CSS" equivalent tokens from logic.
 */
export const theme = {
  sidebar: {
    width: '25%',
    height: '100%',
    border: { type: 'line' },
    style: {

      selected: {
        bold: false,
      },
      label: { bold: true }
    }
  },
  mainContent: {
    left: '25%',
    width: '75%',
    height: '100%',
    border: { type: 'line' }
  },
  statusBar: {
    style: {
      bold: true,
    },
  }
};
