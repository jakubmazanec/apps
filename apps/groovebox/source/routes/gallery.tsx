import {useEffect, useRef, useState} from 'react';
import {type MetaFunction} from 'react-router';

import {STATES} from '../gallery/states.js';

export const meta: MetaFunction = () => [{title: 'Groovebox screen gallery'}];

const urls = import.meta.glob(
  [
    '../../../../packages/groovebox-core/scenes/**/*.png',
    '../../../../docs/superpowers/specs/2026-11-07-groovebox-look/*.png',
  ],
  {eager: true, query: '?url', import: 'default'},
);

function urlOf(path: string) {
  let url = urls[path];

  if (url === undefined) {
    throw new Error(`The gallery has no file ${path}`);
  }

  return url;
}

// A picture at 2 x 2 device pixels a screen pixel at every display scale: the canvas is 960 x 544
// device px, and its backing store is its own box in device px, so the browser never rescales it
function Picture({src, label, ratio}: {src: string; label: string; ratio: number}) {
  let canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    let element = canvas.current as HTMLCanvasElement;
    let picture = new Image();
    picture.src = src;
    let observer = new ResizeObserver(([entry]) => {
      let size = entry?.devicePixelContentBoxSize[0];

      if (size !== undefined) {
        void picture.decode().then(() => {
          element.width = size.inlineSize;
          element.height = size.blockSize;
          let context = element.getContext('2d') as CanvasRenderingContext2D;
          context.imageSmoothingEnabled = false;
          context.drawImage(picture, 0, 0, 2 * picture.width, 2 * picture.height);
        });
      }
    });
    observer.observe(element, {box: 'device-pixel-content-box'});

    return () => {
      observer.disconnect();
    };
  }, [src]);

  return (
    <canvas
      ref={canvas}
      className="max-w-none shrink-0"
      style={{width: 960 / ratio, height: 544 / ratio}}
    >
      {label}
    </canvas>
  );
}

// Every picture at 2 device pixels per screen pixel. The page scrolls
export default function Gallery() {
  let [ratio, setRatio] = useState(1);

  // The window sends no resize when only the display scale changes
  useEffect(() => {
    let query = matchMedia('(resolution: 1dppx)');
    let follow = () => {
      setRatio(window.devicePixelRatio);
      query = matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
      query.addEventListener('change', follow, {once: true});
    };
    follow();

    return () => {
      query.removeEventListener('change', follow);
    };
  }, []);

  return (
    <main className="min-h-screen w-max min-w-full bg-[#f0f0ec] p-4">
      <h1 className="text-xl">Screen gallery</h1>
      <p>
        On the left the frame from the core, on the right the picture Look approved, when there is
        one. Look&apos;s pictures also show other sounds, tracks and a transport group, so only the
        parts both pictures show must match.
      </p>
      {STATES.map((state) => (
        <section key={state.frame} className="mt-6">
          <h2>{state.title}</h2>
          <div className="mt-2 flex gap-4">
            <Picture
              label={state.title}
              ratio={ratio}
              src={urlOf(`../../../../packages/groovebox-core/scenes/${state.frame}`)}
            />
            {state.approved === undefined ? null : (
              <Picture
                src={urlOf(
                  `../../../../docs/superpowers/specs/2026-11-07-groovebox-look/${state.approved}`,
                )}
                label={`${state.title}, as Look drew it`}
                ratio={ratio}
              />
            )}
          </div>
        </section>
      ))}
    </main>
  );
}
