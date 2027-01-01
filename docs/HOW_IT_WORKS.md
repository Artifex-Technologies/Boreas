# How Boreas answers

The answer is worked out in `core/`, a library without a window. It never asks the internet itself: whoever uses it brings the texts that
the addresses in `space.rs`, `clouds.rs` and `weather.rs` answer with. The window is in `app/`. It takes the place, the temperatures and
the kept answers from [`yggdrasil-weather`](https://github.com/Artifex-Technologies/Yggdrasil/tree/main/packages/weather), the library
behind the weather in the top bar, so both always show the same numbers.

## Dark

The sky counts as dark while the sun is at least 12 degrees below the horizon. "Tonight" is the dark time that is now or begins in the next
24 hours. In a polar summer there is none, and the answer is no, whatever Kp is. (`sky.rs`: the short formulas for sun and moon, good to
about 0.1 and 1 degree.)

When the moon is up and more than half lit during the hours of the answer, that is said too: it drowns fainter lights.

## Clear

Open-Meteo gives low, middle, and high clouds for each hour. High clouds count half, because the lights shine through thin ones. Up to 30 %
covered is clear, up to 70 % has gaps.

It is asked for two points: the place, and 100 km farther toward the lights. When the lights stand low, the view to them passes through the
clouds there: at 5 degrees above the horizon it meets high clouds about 110 km away. For lights overhead only the first point counts.

## Near

The lights lie in a ring around the magnetic pole. What counts is the **corrected magnetic latitude**: Boreas follows the line of the
Earth's magnetic field (IGRF-14) from 100 km above the place out to the magnet's equator. For twelve stations of the Tromsø Geophysical
Observatory the result is within 0.35 degrees of what NASA works out (`magnet.rs`, `as_nasa_has_it`).

- **The next hour:** NOAA's OVATION map. The nearest spot with a value of 10 or more says how high the lights stand.
- **Later hours:** the forecast of Kp. At Kp 0 the ring's outer edge is at 66 degrees, and each step brings it 2 degrees closer to the
  equator. That is NOAA's own rule of thumb.

The lights are taken to be 200 km high and visible from up to 1000 km away. From 50 degrees above the horizon they count as overhead, and
below 20 as low.

## The Kp a place needs

The least Kp at which the rule above brings the lights near enough. The Aurora page draws it as a line across the forecast. Where the lights
are near enough at any Kp there is no line.

## The weather

- The temperature is the mean of three models (GFS, ECMWF, ICON), weighted by how well each did at your place once the top bar has
  recorded enough. The pale band around the line, and the pale ends of the bars, reach as far as the models differ.
- What the sky looks like (clear, fog, snow) is Open-Meteo's own choice of model for now and the next hours. For the ten days it is the
  middle one of what the three models say.
- The colors behind the 36 hours are the height of the sun, worked out here, with the clouds over it.

## The notification

The switch on the Aurora page starts `boreas-watch.timer`, which runs `boreas watch` every 20 minutes. It says something when this hour is
dark, at most 30 % covered, and the lights are close enough, and then nothing more until that night is over. By day it asks nobody, and under
clouds only for the clouds. It is an ordinary notification: Do Not Disturb keeps it quiet.

## The map

- **The lights:** for "Now" NOAA's OVATION map, for later hours the ring that belongs to the forecast of Kp, with the same edges as above.
  How strong the ring is drawn is a guess, where it lies is not. Daylight hides it.
- **The dashed line:** up to here the lights can be seen low in the sky at that Kp. It is the edge of the ring plus the 1000 km.
- **The clouds:** low, middle, and high ones from Open-Meteo, weighted as above, at 176 points over the map and evenly between them. Small
  gaps do not show. Open-Meteo counts each point as a call and gives everybody 5000 an hour, so the map asks for new clouds only when it
  has been moved far and is still again, and seven times an hour at most.
- **The night:** the height of the sun at every point.
- **The projection** keeps distances and directions from the middle right, also at a pole (azimuthal equidistant).

## Known limitations

- Kp is one number for the whole planet and three hours. The lights often come in bursts of minutes.
- The ring's inner edge, used far north of it only, is an estimate (75 degrees).
- City lights, mountains, and the color of the sky in the first hour of darkness are not taken into account.
