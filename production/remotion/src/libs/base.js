// Disponível em toda cena em código.
import * as d3 from "d3";
import { feature } from "topojson-client";
import countries from "i18n-iso-countries";
import world from "world-atlas/countries-110m.json";

globalThis.d3 = d3;
/** Países em GeoJSON. properties: name (em inglês) e iso (três letras). */
globalThis.world = feature(world, world.objects.countries);
for (const f of globalThis.world.features) f.properties.iso = countries.numericToAlpha3(f.id) ?? "";
