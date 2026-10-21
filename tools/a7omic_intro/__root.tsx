import { useEffect, useState } from 'react';
import { AbsoluteFill, Audio, Composition, Img, continueRender, delayRender, registerRoot, staticFile, useCurrentFrame } from 'remotion';
import { motion, cubicBezier } from 'motion/react';

const __ease = cubicBezier(0.16, 1, 0.3, 1);
const __mint = '#3be0bc';
const __blue = '#4e8cff';

function progress(frame: number, start: number, duration: number) {

  return __ease(Math.min(1, Math.max(0, (frame - start) / duration)));

}

function window_opacity(frame: number, start: number, end: number) {

  return progress(frame, start, 35) * (1 - progress(frame, end, 30));

}

/**begin intro */
export function __intro() {

  const frame = useCurrentFrame();
  const [font_ready] = useState(() => delayRender('Load brand typeface'));
  useEffect(() => {

    const font = new FontFace('Inter', `url(${staticFile('inter.woff2')})`, { weight: '100 900' });
    font.load().then((loaded) => {

      document.fonts.add(loaded);
      continueRender(font_ready);

    }).catch(() => continueRender(font_ready));

  }, [font_ready]);
  const reveal = progress(frame, 36, 105);
  const title = progress(frame, 180, 85);
  const final = progress(frame, 445, 90);
  const end = 1 - progress(frame, 690, 29);
  const glow = 0.35 + 0.16 * Math.sin(frame / 115);

  return (

    <AbsoluteFill style={{ background: '#0b0d13', color: '#f4f7f9', fontFamily: 'Inter, sans-serif', overflow: 'hidden' }}>
      <Audio src={staticFile('sound.wav')} volume={0.65} />
      <motion.div style={{ position: 'absolute', inset: 0, opacity: end }}>
        <motion.div style={{ position: 'absolute', inset: '-25%', opacity: glow, transform: `translate(${Math.sin(frame / 170) * 90}px, ${Math.cos(frame / 150) * 50}px) rotate(-18deg)`, background: 'radial-gradient(ellipse at 30% 58%, #3be0bc66, transparent 44%), radial-gradient(ellipse at 72% 48%, #4e8cff77, transparent 45%)', filter: 'blur(65px)' }} />
        <div style={{ position: 'absolute', inset: 0, background: 'radial-gradient(ellipse at center, transparent 25%, #0b0d13c9 100%)' }} />
        <motion.div style={{ position: 'absolute', inset: 72, border: '1px solid #ffffff0b', opacity: progress(frame, 40, 80) }} />
        <div style={{ position: 'absolute', left: 108, top: 102, fontSize: 15, letterSpacing: 5, color: '#b7c4cd', opacity: progress(frame, 30, 60) }}>A7OMIC / EXTERNAL</div>
        <div style={{ position: 'absolute', right: 108, top: 102, display: 'flex', gap: 12, alignItems: 'center', opacity: progress(frame, 45, 60) }}><span style={{ width: 5, height: 5, background: __mint, borderRadius: '50%' }}/><span style={{ fontSize: 13, letterSpacing: 4, color: '#82959f' }}>INTRODUCING</span></div>

        <motion.div style={{ position: 'absolute', inset: 0, display: 'grid', placeItems: 'center', opacity: window_opacity(frame, 0, 168) }}>
          {[0, 1, 2].map((index) => (

            <motion.div key={index} style={{ position: 'absolute', width: 480 + index * 170, height: 480 + index * 170, borderRadius: '50%', border: `1px solid ${index === 0 ? '#3be0bc44' : '#769fac18'}`, transform: `scale(${0.75 + reveal * 0.25}) rotateX(56deg) rotate(${frame * 0.12 + index * 35}deg)`, opacity: reveal }} />

          ))}
          <motion.div style={{ width: 240, transform: `translateY(${(1 - reveal) * 65}px) scale(${0.84 + reveal * 0.16})`, opacity: reveal, filter: `blur(${(1 - reveal) * 16}px) drop-shadow(0 12px 60px #3be0bc30)` }}><Img src={staticFile('logo.svg')} style={{ width: '100%' }} /></motion.div>
          <motion.div style={{ position: 'absolute', top: 760, fontSize: 15, letterSpacing: 9, color: '#b1c9cb', opacity: progress(frame, 88, 50) }}>A NEW PERSPECTIVE</motion.div>
        </motion.div>

        <motion.div style={{ position: 'absolute', inset: 0, display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'center', opacity: window_opacity(frame, 180, 395), transform: `scale(${1 + progress(frame, 250, 180) * 0.035})` }}>
          <motion.div style={{ fontSize: 17, letterSpacing: 9, color: __mint, marginBottom: 36, opacity: title }}>MEET YOUR NEXT ADVANTAGE</motion.div>
          <div style={{ overflow: 'hidden', padding: '0 25px 12px' }}><motion.div style={{ fontSize: 208, fontWeight: 650, lineHeight: 1.05, letterSpacing: -15, transform: `translateY(${(1 - title) * 220}px)` }}>A7OMIC<span style={{ color: __mint }}>.</span></motion.div></div>
          <motion.div style={{ fontSize: 57, fontWeight: 350, letterSpacing: 26 - title * 12, color: '#bbd0d7', marginTop: 28, transform: `translateY(${(1 - progress(frame, 212, 80)) * 40}px)`, opacity: progress(frame, 212, 80) }}>EXTERNAL</motion.div>
          <motion.div style={{ height: 2, width: 300 * progress(frame, 250, 90), background: `linear-gradient(90deg, transparent, ${__mint}, ${__blue}, transparent)`, marginTop: 56 }} />
        </motion.div>

        <motion.div style={{ position: 'absolute', inset: 0, display: 'flex', alignItems: 'center', justifyContent: 'center', flexDirection: 'column', opacity: final, transform: `translateY(${(1 - final) * 35}px)` }}>
          <motion.div style={{ width: 96, height: 88, marginBottom: 49, filter: 'drop-shadow(0 0 45px #3be0bc40)', transform: `scale(${0.85 + final * 0.15})` }}><Img src={staticFile('logo.svg')} style={{ width: '100%' }} /></motion.div>
          <div style={{ fontSize: 107, fontWeight: 570, letterSpacing: -6 }}>A7OMIC <span style={{ fontWeight: 330, color: '#a9c0cb' }}>External</span></div>
          <motion.div style={{ display: 'flex', gap: 24, alignItems: 'center', fontSize: 19, letterSpacing: 3, color: '#8ea7b0', marginTop: 36, opacity: progress(frame, 495, 60) }}><span>A NEW PERSPECTIVE.</span><span style={{ width: 4, height: 4, background: __mint, borderRadius: '50%' }} /><span>YOUR NEXT MOVE.</span></motion.div>
        </motion.div>

        <motion.div style={{ position: 'absolute', left: 108, bottom: 103, fontSize: 12, letterSpacing: 4, color: '#5f7884', opacity: progress(frame, 45, 60) }}>DESIGNED TO STAND APART</motion.div>
        <div style={{ position: 'absolute', right: 108, bottom: 106, width: 110, height: 1, background: '#ffffff16' }}><motion.div style={{ height: 1, width: `${frame / 719 * 100}%`, background: `linear-gradient(90deg, ${__mint}, ${__blue})` }} /></div>
      </motion.div>
    </AbsoluteFill>

  );

}

/**begin root */
export function __root() {

  return (

    <Composition id="A7omicIntro" component={__intro} durationInFrames={720} fps={60} width={1920} height={1080} />

  );

}

registerRoot(__root);
