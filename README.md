<h1 align="center">Boreas</h1>

<p align="center">Weather and the northern lights: can I see them tonight, and why not?</p>

<p align="center">
  <a href="#try-it">Try it</a> ·
  <a href="docs/HOW_IT_WORKS.md">How it works</a>
</p>

<p align="center"><a href="LICENSE"><img src="https://img.shields.io/badge/license-MPL--2.0-blue.svg" alt="License"></a></p>

Boreas is going to be the weather app of [Yggdrasil](https://github.com/Artifex-Technologies/Yggdrasil), the desktop of
[Labyrinth OS](https://github.com/Artifex-Technologies/Labyrinth_OS). **It is at its beginning: there is no window yet.** What works is the
part that answers the question above, for any place on Earth, north or south.

## What it says

```
They could be overhead from 03:00 between clouds.
  + Dark until 06:51
  + Gaps in the clouds: 03:00 to 06:51
  + Near enough: all night
```

Three things have to come together, and each has its reason in the answer:

| | Where it comes from |
| --- | --- |
| **Is it dark?** | the sun's height, worked out here |
| **Is the sky clear?** | clouds above you, and 100 km farther toward the lights |
| **Are the lights near enough?** | NOAA's map for the next hour, its forecast of Kp after that, and your magnetic latitude |

## What is coming

- A window with the weather and the northern lights: tonight hour by hour, Kp for three days, and the solar wind.
- A map with the lights, the clouds, and the night.
- A notification when the lights could be seen. It stays off until you switch it on.

## Try it

With stable Rust and curl. Give it a latitude and a longitude:

```sh
cargo run --example tonight -- 69.65 18.96
```

## Good to know

- **No account and no key.** NOAA's files are the same for everybody, so NOAA does not learn your place. Open-Meteo is asked for the clouds
  at your coordinates, rounded to about a kilometer.
- **It says "could".** Kp and NOAA's map are averages. A night can turn out better or worse.
- City lights, mountains, and trees are not taken into account.

## Notices

- Space weather: [NOAA Space Weather Prediction Center](https://www.swpc.noaa.gov/), public domain.
- Clouds: [Open-Meteo.com](https://open-meteo.com/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), free for non-commercial use.
- The Earth's magnetic field: [IGRF-14](https://www.ncei.noaa.gov/products/international-geomagnetic-reference-field), International
  Association of Geomagnetism and Aeronomy.
