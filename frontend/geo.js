// geo.js
// Converts satellite positions to coordinates on a map.

// WGS84 ellipsoid
const SEMI_MAJOR_AXIS = 6378137;
const FLATTENING = 1 / 298.257223563;
const ECCENTRICITY_SQUARED = FLATTENING * (2 - FLATTENING);

const RADIANS_TO_DEGREES = 180 / Math.PI;

// ECEF meters to { latitude, longitude } in degrees and { height } in meters
// above the ellipsoid.
export function ecefToGeodetic([x, y, z]) {
  const axisDistance = Math.hypot(x, y);
  let latitude = Math.atan2(z, axisDistance * (1 - ECCENTRICITY_SQUARED));
  let primeVertical;
  // Converges in a few steps, faster the higher the point.
  for (let i = 0; i < 6; i += 1) {
    const sin = Math.sin(latitude);
    primeVertical = SEMI_MAJOR_AXIS / Math.sqrt(1 - ECCENTRICITY_SQUARED * sin * sin);
    latitude = Math.atan2(z + ECCENTRICITY_SQUARED * primeVertical * sin, axisDistance);
  }

  const sin = Math.sin(latitude);
  // Unlike axisDistance / cos(latitude), this also works at the poles.
  const height =
    axisDistance * Math.cos(latitude) +
    z * sin -
    SEMI_MAJOR_AXIS * Math.sqrt(1 - ECCENTRICITY_SQUARED * sin * sin);

  return {
    latitude: latitude * RADIANS_TO_DEGREES,
    longitude: Math.atan2(y, x) * RADIANS_TO_DEGREES,
    height
  };
}

// Cut a path of [latitude, longitude] points where it crosses 180°, so that it
// leaves the map at one edge and comes back at the other instead of being drawn
// straight across.
export function splitAtAntimeridian(points) {
  if (points.length === 0) return [];

  const parts = [[points[0]]];
  for (let i = 1; i < points.length; i += 1) {
    const [fromLatitude, fromLongitude] = points[i - 1];
    const [toLatitude, toLongitude] = points[i];
    if (Math.abs(toLongitude - fromLongitude) > 180) {
      const edge = fromLongitude > 0 ? 180 : -180;
      const distance = toLongitude + 2 * edge - fromLongitude;
      const fraction = distance === 0 ? 0 : (edge - fromLongitude) / distance;
      const latitude = fromLatitude + fraction * (toLatitude - fromLatitude);
      parts[parts.length - 1].push([latitude, edge]);
      parts.push([[latitude, -edge]]);
    }
    parts[parts.length - 1].push(points[i]);
  }
  return parts;
}
