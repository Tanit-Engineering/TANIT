const fs = require('fs');
const html = fs.readFileSync('docs/design/tanit-ui/tanit_workspace.html', 'utf8');
const startIdx = html.indexOf('const RIBBON_SRC = `') + 'const RIBBON_SRC = `'.length;
const endIdx = html.indexOf('`;', startIdx);
const src = html.slice(startIdx, endIdx);

let currentTab = '', currentGroup = '';
let tabs = 0, groups = 0, items = 0;
let tabList = {};

src.split('\n').forEach(line => {
    line = line.trim();
    if (!line) return;
    if (line.startsWith('@')) {
        currentTab = line.slice(1);
        tabs++;
        tabList[currentTab] = {};
    } else if (line.startsWith('#')) {
        currentGroup = line.slice(1);
        groups++;
        tabList[currentTab][currentGroup] = [];
    } else if (!line.startsWith('>')) {
        let isToggle = line.startsWith('+');
        let isVariant = line.startsWith('^');
        let isLayout = line.startsWith('~');
        if (!isLayout) {
            items++;
            let clean = (isToggle || isVariant) ? line.slice(1) : line;
            let parts = clean.split('|');
            tabList[currentTab][currentGroup].push({ name: parts[0], line: line, isVariant });
        }
    }
});

console.log({ tabs, groups, items });
