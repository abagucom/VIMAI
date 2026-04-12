const blessed = require('blessed');
const screen = blessed.screen();
const list = blessed.list({
    parent: screen,
    mouse: true,
    height: 10,
    items: ['1','2','3','4','5','6','7','8','9','10'],
});
list.on('wheeldown', () => list.pushItem('down'));
list.on('wheelup', () => list.pushItem('up'));
screen.key('q', () => process.exit(0));
screen.render();
setTimeout(() => process.exit(0), 1000);
