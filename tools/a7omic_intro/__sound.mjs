import { writeFileSync } from 'node:fs';

const __rate = 48000;
const __length = __rate * 12;
const __data = Buffer.alloc(44 + __length * 4);
__data.write('RIFF', 0);
__data.writeUInt32LE(__data.length - 8, 4);
__data.write('WAVEfmt ', 8);
__data.writeUInt32LE(16, 16);
__data.writeUInt16LE(1, 20);
__data.writeUInt16LE(2, 22);
__data.writeUInt32LE(__rate, 24);
__data.writeUInt32LE(__rate * 4, 28);
__data.writeUInt16LE(4, 32);
__data.writeUInt16LE(16, 34);
__data.write('data', 36);
__data.writeUInt32LE(__length * 4, 40);
let seed = 7;
let low = 0;
for (let i = 0; i < __length; i++) {

  const time = i / __rate;
  const fade = Math.min(1, time / 1.4, Math.max(0, (12 - time) / 1.3));
  seed = (1664525 * seed + 1013904223) >>> 0;
  low = low * 0.92 + ((seed / 4294967296) * 2 - 1) * 0.08;
  let sample = 0;
  for (const frequency of [110, 164.8138, 220, 277.1826, 329.6276]) {

    sample += Math.sin(time * Math.PI * 2 * frequency) * 0.023 * (0.8 + 0.2 * Math.sin(time * 0.6));

  }
  for (const cue of [0.7, 3.05, 7.45]) {

    const delta = time - cue;
    sample += low * Math.exp(-Math.pow((delta + 0.18) / 0.28, 2)) * 0.28;
    if (delta >= 0) sample += Math.sin(2 * Math.PI * (62 * delta + 3 * (1 - Math.exp(-delta * 8)))) * Math.exp(-delta * 4) * 0.16;

  }
  if (time > 7.55) sample += Math.sin(2 * Math.PI * 659.255 * (time - 7.55)) * Math.exp(-(time - 7.55) * 1.7) * 0.055;
  const value = Math.round(Math.max(-0.95, Math.min(0.95, sample * fade)) * 32767);
  __data.writeInt16LE(value, 44 + i * 4);
  __data.writeInt16LE(value, 46 + i * 4);

}
writeFileSync(new URL('./public/sound.wav', import.meta.url), __data);
