import { geoArea, geoMercator, geoPath, type GeoPermissibleObjects } from "d3-geo";
import countries from "i18n-iso-countries";
import portuguese from "i18n-iso-countries/langs/pt.json";
import { useLayoutEffect, useMemo, useRef } from "react";
import { AbsoluteFill, interpolate, useCurrentFrame, useVideoConfig } from "remotion";
import { feature } from "topojson-client";
import far from "world-atlas/countries-110m.json";
import near from "world-atlas/countries-50m.json";
import { FONTS } from "./layers";
import type { Of } from "./types";
import { CLAMP, EASE } from "./Video";
import { Easing } from "remotion";

countries.registerLocale(portuguese as Parameters<typeof countries.registerLocale>[0]);

type Country = GeoPermissibleObjects & { id?: string };

const shapes = (atlas: unknown) => {
  const topology = atlas as { objects: { countries: unknown } };
  const collection = feature(topology as never, topology.objects.countries as never) as unknown as { features: Country[] };
  return collection.features;
};

/** A maior parte do território, para o nome não cair no mar entre ilhas distantes. */
function mainland(country: Country): GeoPermissibleObjects {
  const shape = (country as { geometry?: { type: string; coordinates: number[][][][] } }).geometry;
  if (shape?.type !== "MultiPolygon") return country;
  const parts = shape.coordinates.map((coordinates) => ({ type: "Polygon" as const, coordinates }));
  return parts.reduce((a, b) => (geoArea(b) > geoArea(a) ? b : a));
}

/** Contornos já projetados, no maior zoom da cena. */
function outline(features: Country[], scale: number) {
  const projection = geoMercator().scale(scale).translate([0, 0]);
  const plain = geoPath(projection);
  const countries = features.map((c) => {
    const path = new Path2D();
    let last = [Infinity, Infinity];
    geoPath(projection, {
      beginPath: () => {},
      moveTo: (x, y) => path.moveTo((last = [x, y])[0], y),
      lineTo: (x, y) => {
        // Pontos a menos de um terço de pixel não aparecem, e são a maioria.
        if (Math.abs(x - last[0]) + Math.abs(y - last[1]) >= 0.35) path.lineTo((last = [x, y])[0], y);
      },
      closePath: () => path.closePath(),
      arc: () => {},
    })(c);
    return { id: c.id, path, box: plain.bounds(c) };
  });
  return { scale, origin: projection([0, 0])!, countries };
}

/** Mapa com dados da Natural Earth, de domínio público, incluídos no motor. */
export function MapView({ layer, duration }: { layer: Of<"map">; duration: number }) {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const closest = Math.max(layer.zoom, layer.to_zoom ?? 0);
  const features = useMemo(() => shapes(closest > 2.5 ? near : far), [closest]);
  const wanted = useMemo(() => new Set(layer.highlight.map((c) => countries.alpha3ToNumeric(c))), [layer.highlight]);

  const t = interpolate(frame, [0, duration * fps], [0, 1], { ...CLAMP, easing: Easing.inOut(Easing.cubic) });
  const mix = (a: number, b: number) => a + (b - a) * t;
  const to = layer.to_center ?? layer.center;
  // O zoom é multiplicativo: interpolar o logaritmo deixa a velocidade constante.
  const zoom = Math.exp(mix(Math.log(layer.zoom), Math.log(layer.to_zoom ?? layer.zoom)));
  const projection = geoMercator()
    .center([mix(layer.center[0], to[0]), mix(layer.center[1], to[1])])
    .scale((Math.max(width, height) / (2 * Math.PI)) * zoom)
    .translate([width / 2, height / 2])
    .clipExtent([[-50, -50], [width + 50, height + 50]]);
  const path = geoPath(projection);
  const unit = Math.min(width, height) / 100;
  const widest = (Math.max(width, height) / (2 * Math.PI)) * closest;
  const land = useMemo(() => outline(features, widest * window.devicePixelRatio), [features, widest]);
  const centers = useMemo(() => new Map(features.filter((c) => c.id !== undefined && wanted.has(c.id)).map((c) => [c, mainland(c)])), [features, wanted]);
  const appear = interpolate(frame, [0.3 * fps, 1.1 * fps], [0, 1], { ...CLAMP, easing: EASE });
  const draw = interpolate(frame, [0.5 * fps, Math.max(1.5, duration * 0.6) * fps], [0, 1], { ...CLAMP, easing: Easing.inOut(Easing.cubic) });
  const label = { fontFamily: FONTS.sans.family, fontWeight: 650, fill: layer.text, paintOrder: "stroke", stroke: layer.water, strokeWidth: unit * 0.6 } as const;

  // São milhares de contornos novos a cada quadro: em SVG, eram o mais lento do vídeo.
  const canvas = useRef<HTMLCanvasElement>(null);
  useLayoutEffect(() => {
    const target = canvas.current;
    const context = target?.getContext("2d");
    if (!target || !context) return;
    // Em 4K, a página é ampliada: o mapa precisa dos pixels de verdade.
    const scale = window.devicePixelRatio;
    target.width = Math.round(width * scale);
    target.height = Math.round(height * scale);
    // Na projeção de Mercator, aproximar e mover é só ampliar e deslocar o mesmo desenho.
    const [x0, y0] = land.origin;
    const [x1, y1] = projection([0, 0])!;
    const grow = projection.scale() / land.scale;
    context.setTransform(scale * grow, 0, 0, scale * grow, scale * (x1 - x0 * grow), scale * (y1 - y0 * grow));
    context.lineWidth = (unit * 0.12) / grow;
    context.lineJoin = "round";
    context.strokeStyle = layer.water;
    const seen = land.countries.filter(({ box: [[left, top], [right, bottom]] }) => {
      const at = (v: number, from: number, to: number) => (v - from) * grow + to;
      return at(right, x0, x1) > -9 && at(left, x0, x1) < width + 9 && at(bottom, y0, y1) > -9 && at(top, y0, y1) < height + 9;
    });
    for (const { id, path } of seen) {
      context.fillStyle = layer.land;
      context.fill(path);
      context.stroke(path);
      if (id !== undefined && wanted.has(id)) {
        context.globalAlpha = appear;
        context.fillStyle = layer.accent;
        context.fill(path);
        context.globalAlpha = 1;
      }
    }
  });

  return (
    <AbsoluteFill style={{ backgroundColor: layer.water }}>
      <canvas ref={canvas} style={{ position: "absolute", width, height }} />
      <svg width={width} height={height} style={{ position: "absolute" }}>
        {layer.labels &&
          features.map((c, i) => {
            if (c.id === undefined || !wanted.has(c.id)) return null;
            const [x, y] = path.centroid(centers.get(c)!);
            const code = countries.numericToAlpha3(c.id);
            if (!Number.isFinite(x) || !code) return null;
            return (
              <text key={i} x={x} y={y} textAnchor="middle" fontSize={unit * 3.4} opacity={appear} {...label}>
                {countries.getName(code, "pt")}
              </text>
            );
          })}
        {layer.routes.map((route, i) => {
          const line = { type: "LineString", coordinates: route } as GeoPermissibleObjects;
          return (
            <path
              key={i} d={path(line) ?? ""} pathLength={1} fill="none" stroke={layer.accent} strokeWidth={unit * 0.7}
              strokeLinecap="round" strokeLinejoin="round" strokeDasharray={1} strokeDashoffset={1 - draw}
            />
          );
        })}
        {layer.points.map((p, i) => {
          const at = projection(p.at);
          if (!at) return null;
          return (
            <g key={i} opacity={appear}>
              <circle cx={at[0]} cy={at[1]} r={unit * 1.1} fill={layer.accent} stroke={layer.text} strokeWidth={unit * 0.3} />
              <text x={at[0] + unit * 2} y={at[1] + unit * 1.1} fontSize={unit * 3.2} {...label}>{p.label}</text>
            </g>
          );
        })}
      </svg>
    </AbsoluteFill>
  );
}
