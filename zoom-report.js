ObjC.import('Cocoa');
ObjC.import('ApplicationServices');

const ZOOM = 'us.zoom.xos';
const MEETING_WINDOW = 'zm.meeting.window.main';
const MAX_NODES = 4000;
const MAX_DEPTH = 60;
const STATES = ['Computer audio unmuted', 'Computer audio muted', 'Phone audio unmuted', 'Phone audio muted',
  'No audio connected', 'Video on', 'Video off', 'active speaker'];
const TAGS = /\s*\((?:(?:me|host|co-host|guest)(?:, )?)+\)\s*$/i;
const LISTS = ['AXTable', 'AXOutline', 'AXList'];
const INPUTS = ['AXTextField', 'AXTextArea', 'AXComboBox', 'AXWebArea'];
const FREE_TEXT = ['AXStaticText', 'AXUnknown', 'AXGroup', 'AXImage'];
const USEFUL = /talking|speaking|speaker|screen|transcript|caption|participant/i;
const PLAIN = ['AXRole', 'AXSubrole', 'AXRoleDescription', 'AXIdentifier', 'AXOrientation'];
const SKIP = ['AXChildren', 'AXParent', 'AXWindow', 'AXTopLevelUIElement', 'AXFrame', 'AXPosition', 'AXSize',
  'AXActivationPoint', 'AXChildrenInNavigationOrder', 'AXVisibleCharacterRange', 'AXSharedCharacterRange'];

const people = new Map();
let nodeCount = 0;

function bind() {
  ObjC.bindFunction('AXIsProcessTrusted', ['bool', []]);
  ObjC.bindFunction('AXUIElementCreateApplication', ['id', ['int']]);
  ObjC.bindFunction('AXUIElementCopyAttributeNames', ['int', ['id', 'id *']]);
  ObjC.bindFunction('AXUIElementCopyAttributeValue', ['int', ['id', 'id', 'id *']]);
  ObjC.bindFunction('AXUIElementCopyMultipleAttributeValues', ['int', ['id', 'id', 'int', 'id *']]);
  ObjC.bindFunction('AXUIElementSetMessagingTimeout', ['int', ['id', 'float']]);
}

function copyValue(element, name) {
  const out = Ref();
  const error = $.AXUIElementCopyAttributeValue(element, $(name), out);
  return { error, value: error === 0 ? out[0] : null };
}

function items(array) {
  const list = [];
  if (!array || !array.isKindOfClass($.NSArray)) return list;
  for (let i = 0; i < array.count; i++) list.push(array.objectAtIndex(i));
  return list;
}

function plain(value) {
  if (!value || value.isNil()) return undefined;
  if (value.isKindOfClass($.NSString)) return ObjC.unwrap(value);
  if (value.isKindOfClass($.NSAttributedString)) return ObjC.unwrap(value.string);
  if (value.isKindOfClass($.NSNumber)) return Number(ObjC.unwrap(value));
  if (value.isKindOfClass($.NSArray)) return { note: `[${value.count} items]` };
  if (value.isKindOfClass($.NSData)) return { note: `[${value.length} bytes]` };
  return undefined;
}

function scan(element, depth, parent, index) {
  nodeCount += 1;
  const attrs = {};
  let children = [];
  const namesOut = Ref();
  if ($.AXUIElementCopyAttributeNames(element, namesOut) === 0) {
    const names = items(namesOut[0]).map(name => ObjC.unwrap(name));
    const wanted = names.filter(name => !SKIP.includes(name));
    const out = Ref();
    if (wanted.length && $.AXUIElementCopyMultipleAttributeValues(element, $(wanted), 0, out) === 0) {
      items(out[0]).forEach((value, i) => {
        const got = plain(value);
        if (got !== undefined) attrs[wanted[i]] = got;
      });
    }
    if (names.includes('AXChildren')) children = items(copyValue(element, 'AXChildren').value);
  }
  const role = attrs.AXRole || 'unknown';
  const isTile = role === 'AXTabGroup';
  const node = {
    depth, role, attrs, children: [],
    path: `${parent ? parent.path + ' > ' : ''}${role}${attrs.AXIdentifier ? '#' + attrs.AXIdentifier : ''}[${index}]`,
    meeting: parent ? parent.meeting : attrs.AXIdentifier === MEETING_WINDOW,
    inTile: isTile || Boolean(parent && parent.inTile),
    inList: !isTile && Boolean(parent && (parent.inList || LISTS.includes(parent.role))),
  };
  if (depth < MAX_DEPTH) {
    children.forEach((child, i) => {
      if (nodeCount < MAX_NODES) node.children.push(scan(child, depth + 1, node, i));
    });
  }
  return node;
}

function walk(node, visit) {
  visit(node);
  node.children.forEach(child => walk(child, visit));
}

function addPerson(text) {
  const name = text.replace(TAGS, '').trim();
  if (name && !people.has(name)) people.set(name, `Person ${people.size + 1}`);
}

function tileName(text) {
  const parts = text.split(', ');
  let found = false;
  while (parts.length && STATES.includes(parts[parts.length - 1])) {
    parts.pop();
    found = true;
  }
  return found ? parts.join(', ') : '';
}

function findPeople(node) {
  const text = node.attrs.AXDescription;
  if (typeof text === 'string') {
    addPerson(tileName(text));
    const profile = text.match(/^View (.+)['’]s profile$/);
    if (profile) addPerson(profile[1]);
    const screen = text.match(/^(.+)['’]s screen(?:,|$)/);
    if (screen && node.meeting) addPerson(screen[1]);
  }
  for (const value of Object.values(node.attrs)) {
    if (node.inList && typeof value === 'string' && TAGS.test(value)) addPerson(value);
  }
  if (node.inList && node.role === 'AXCell') {
    const texts = node.children.filter(c => c.role === 'AXStaticText' && typeof c.attrs.AXValue === 'string');
    if (texts.length > 1 && texts[0].attrs.AXValue.length <= 60) addPerson(texts[0].attrs.AXValue);
  }
}

const escape = text => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

function mask(text) {
  const targets = [];
  for (const [name, label] of people) {
    targets.push([name, label]);
    for (const word of name.split(/[\s,]+/)) {
      if (word.length >= 3 && word !== name) targets.push([word, label]);
    }
  }
  targets.sort((a, b) => b[0].length - a[0].length);
  const labels = [];
  let out = text;
  for (const [target, label] of targets) {
    const pattern = new RegExp(`(^|[^\\p{L}\\p{N}])${escape(target)}(?![\\p{L}\\p{N}])`, 'giu');
    out = out.replace(pattern, (_, before) => `${before}\u0000${labels.push(label) - 1}\u0001`);
  }
  return out.replace(/\u0000(\d+)\u0001/g, (_, i) => labels[Number(i)]);
}

function show(node, name, value) {
  if (typeof value === 'number') return String(value);
  if (typeof value !== 'string') return value.note;
  const hidden = `<hidden, ${value.length} characters>`;
  if (value === '') return '""';
  if (PLAIN.includes(name)) return value;
  if (people.has(value)) return people.get(value);
  if (!node.meeting || INPUTS.includes(node.role) || /URL|Document|Filename/.test(name)) return hidden;
  if (node.role === 'AXWindow') return /^Zoom( Meeting| Workplace)?$/.test(value) ? value : hidden;
  const masked = mask(value);
  if (node.inTile && node.role === 'AXTabGroup') return masked === value ? hidden : masked;
  if (node.inList) return TAGS.test(value) || STATES.some(s => value.includes(s)) ? masked : hidden;
  if (value.length > 120) return hidden;
  if (FREE_TEXT.includes(node.role) && !(value.length <= 80 && USEFUL.test(value))) return hidden;
  return masked;
}

function line(node) {
  const shown = Object.entries(node.attrs)
    .filter(([name, value]) => name !== 'AXRole' && value !== '')
    .map(([name, value]) => `${name}=${show(node, name, value)}`);
  return `${'  '.repeat(node.depth)}${node.role} ${shown.join(' | ')}`;
}

function newestRow(table) {
  const rows = table.children.filter(child => child.role === 'AXRow');
  for (let i = rows.length - 1; i >= 0; i--) {
    const texts = [];
    walk(rows[i], node => {
      if (node.role === 'AXStaticText' && typeof node.attrs.AXValue === 'string') texts.push(show(node, 'AXValue', node.attrs.AXValue));
    });
    if (texts.length) return `row ${i + 1} of ${rows.length}: ${texts.join(' / ')}`;
  }
  return `no text in ${rows.length} rows`;
}

function snapshot(windows) {
  const facts = new Map();
  const order = [];
  for (const window of windows.filter(w => w.meeting)) {
    const visit = (node, tile) => {
      let owner = tile;
      if (node.role === 'AXTabGroup' && typeof node.attrs.AXDescription === 'string') {
        const name = [...people].find(([person]) => node.attrs.AXDescription.startsWith(person));
        const label = name ? name[1] : 'unknown tile';
        order.push(label);
        owner = { label: `TILE ${label}`, path: node.path };
      }
      if (LISTS.includes(node.role)) facts.set(`LIST ${node.path}`, newestRow(node));
      if (!node.path.includes('AXScrollBar')) {
        for (const [name, value] of Object.entries(node.attrs)) {
          const text = show(node, name, value);
          if (node.inList && !(typeof value === 'string' && STATES.some(s => value.includes(s)))) continue;
          const key = owner
            ? `${owner.label}${node.path.slice(owner.path.length)} ${name}`
            : `${node.path} ${name}`;
          facts.set(key, text);
        }
      }
      node.children.forEach(child => visit(child, owner));
    };
    visit(window, null);
  }
  facts.set('TILE ORDER', order.join(', '));
  return facts;
}

function readWindows(app) {
  const { error, value } = copyValue(app, 'AXWindows');
  if (error !== 0) return { error, windows: [] };
  nodeCount = 0;
  const windows = items(value).map((element, i) => scan(element, 0, null, i));
  windows.forEach(window => walk(window, findPeople));
  return { error: 0, windows };
}

function record(app, seconds, header, say) {
  const report = [...header];
  const started = Date.now();
  const elapsed = () => `+${((Date.now() - started) / 1000).toFixed(1)}s`;
  let before = null;
  let reads = 0;
  let slowest = 0;
  let lastError = 0;
  while (Date.now() - started < seconds * 1000) {
    const at = Date.now();
    const { error, windows } = readWindows(app);
    slowest = Math.max(slowest, Date.now() - at);
    reads += 1;
    if (error !== lastError) report.push(`${elapsed()} reading the windows returned ${error}`);
    lastError = error;
    if (error === 0) {
      if (!before) {
        report.push('', '== Windows ==');
        windows.forEach(window => walk(window, node => report.push(line(node))));
        report.push('', '== Changes ==');
        if (!windows.some(window => window.meeting)) report.push('no meeting window at the start');
      }
      const now = snapshot(windows);
      if (before) {
        for (const key of new Set([...before.keys(), ...now.keys()])) {
          const old = before.get(key);
          const next = now.get(key);
          if (old !== next) report.push(`${elapsed()} ${key}: ${old === undefined ? '(none)' : old} -> ${next === undefined ? '(none)' : next}`);
        }
      }
      before = now;
    }
    if (reads % 10 === 0) say(`Recording: ${elapsed()}`);
    $.NSThread.sleepForTimeInterval(Math.max(0.05, 0.5 - (Date.now() - at) / 1000));
  }
  report.push('', `Reads: ${reads}. Slowest read: ${slowest} ms. People found: ${people.size}.`);
  return report.join('\n') + '\n';
}

function run(argv) {
  bind();
  const seconds = Number(argv[0]) || 60;
  if (!$.AXIsProcessTrusted()) {
    return 'Terminal has no Accessibility access.\nOpen System Settings > Privacy & Security > Accessibility, turn on Terminal, then quit and reopen Terminal.';
  }
  const apps = $.NSRunningApplication.runningApplicationsWithBundleIdentifier(ZOOM);
  if (apps.count === 0) return 'Zoom is not open. Join a meeting, then run this again.';
  const zoom = apps.objectAtIndex(0);
  const bundle = $.NSBundle.bundleWithURL(zoom.bundleURL);
  const version = key => ObjC.unwrap(bundle.objectForInfoDictionaryKey(key));
  const app = $.AXUIElementCreateApplication(zoom.processIdentifier);
  $.AXUIElementSetMessagingTimeout(app, 1);
  console.log(`Recording for ${seconds} seconds. Let people talk.`);
  const text = record(app, seconds, [
    `Zoom ${version('CFBundleShortVersionString')} (${version('CFBundleVersion')})`,
  ], message => console.log(message));
  const path = ObjC.unwrap($.NSHomeDirectory()) + '/zoom-report.txt';
  const saved = $(text).writeToFileAtomicallyEncodingError(path, true, $.NSUTF8StringEncoding, null);
  return saved ? `Saved ${path}. Read it before you share it.` : `Could not save ${path}.`;
}
