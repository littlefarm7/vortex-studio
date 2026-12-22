import { geoArea, geoMercator, geoPath, type GeoPermissibleObjects } from "d3-geo";
import countries from "i18n-iso-countries";
import portuguese from "i18n-iso-countries/langs/pt.json";
import { useMemo } from "react";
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
  const appear = interpolate(frame, [0.3 * fps, 1.1 * fps], [0, 1], { ...CLAMP, easing: EASE });
  const draw = interpolate(frame, [0.5 * fps, Math.max(1.5, duration * 0.6) * fps], [0, 1], { ...CLAMP, easing: Easing.inOut(Easing.cubic) });
  const label = { fontFamily: FONTS.sans.family, fontWeight: 650, fill: layer.text, paintOrder: "stroke", stroke: layer.water, strokeWidth: unit * 0.6 } as const;

  return (
    <AbsoluteFill style={{ backgroundColor: layer.water }}>
      <svg width={width} height={height}>
        {features.map((c, i) => {
          const d = path(c);
          if (!d) return null;
          const chosen = c.id !== undefined && wanted.has(c.id);
          return (
            <g key={i}>
              <path d={d} fill={layer.land} stroke={layer.water} strokeWidth={unit * 0.12} />
              {chosen && <path d={d} fill={layer.accent} opacity={appear} />}
            </g>
          );
        })}
        {layer.labels &&
          features.map((c, i) => {
            if (c.id === undefined || !wanted.has(c.id)) return null;
            const [x, y] = path.centroid(mainland(c));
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
