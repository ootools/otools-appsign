/** Minimal signable IPA fixture shared by smoke scripts. */
import { crc32, deflateRawSync } from 'node:zlib';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

export function makeZip(entries) {
  const chunks = [];
  const central = [];
  let offset = 0;
  for (const entry of entries) {
    const name = Buffer.from(entry.name, 'utf8');
    const raw = Buffer.isBuffer(entry.data) ? entry.data : Buffer.from(entry.data, 'utf8');
    const zipped = deflateRawSync(raw, { level: 9 });
    const useDeflate = zipped.length < raw.length;
    const payload = useDeflate ? zipped : raw;
    const method = useDeflate ? 8 : 0;
    const crc = crc32(raw);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0x0800, 6);
    local.writeUInt16LE(method, 8);
    local.writeUInt32LE(crc, 14);
    local.writeUInt32LE(payload.length, 18);
    local.writeUInt32LE(raw.length, 22);
    local.writeUInt16LE(name.length, 26);
    chunks.push(local, name, payload);
    const dir = Buffer.alloc(46);
    dir.writeUInt32LE(0x02014b50, 0);
    dir.writeUInt16LE(20, 4);
    dir.writeUInt16LE(20, 6);
    dir.writeUInt16LE(0x0800, 8);
    dir.writeUInt16LE(method, 10);
    dir.writeUInt32LE(crc, 16);
    dir.writeUInt32LE(payload.length, 20);
    dir.writeUInt32LE(raw.length, 24);
    dir.writeUInt16LE(name.length, 28);
    dir.writeUInt32LE(offset, 42);
    central.push(dir, name);
    offset += local.length + name.length + payload.length;
  }
  const middle = Buffer.concat(central);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(middle.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...chunks, middle, end]);
}

export function createFixtureIpa(destination) {
  const macho = path.join(root, 'resources', 'zsign', 'macos', 'zsign');
  if (!fs.existsSync(macho)) throw new Error('missing macOS zsign fixture');
  const plist = '<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>'
    + '<key>CFBundleIdentifier</key><string>com.example.fixture</string>'
    + '<key>CFBundleDisplayName</key><string>Fixture</string>'
    + '<key>CFBundleExecutable</key><string>Fixture</string>'
    + '<key>CFBundleVersion</key><string>1</string>'
    + '<key>CFBundleShortVersionString</key><string>1.0</string>'
    + '<key>MinimumOSVersion</key><string>14.0</string></dict></plist>';
  fs.writeFileSync(destination, makeZip([
    { name: 'Payload/Fixture.app/Info.plist', data: plist },
    { name: 'Payload/Fixture.app/Fixture', data: fs.readFileSync(macho) },
  ]));
}
