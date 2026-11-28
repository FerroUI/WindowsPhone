// Orientation is an observation of the rendered screen, never permission to
// rotate an app route. The shell owns that policy. Angles run opposite physical
// rotation: 90 degrees on a portrait-native screen puts its bottom edge RIGHT.
// https://www.w3.org/TR/2022/WD-screen-orientation-20221006/#updating-the-orientation-information
const quarterTurn = value => typeof value === 'number' && Number.isFinite(value)
  && value % 90 === 0 ? ((value % 360) + 360) % 360 : null;
const types = new Set(['portrait-primary', 'portrait-secondary', 'landscape-primary', 'landscape-secondary']);

function handheld(navigator) {
  const hints = navigator.userAgentData;
  const agent = typeof navigator.userAgent === 'string' ? navigator.userAgent : '';
  if (hints?.mobile === true || /^(Android|iOS)$/i.test(hints?.platform || '')
      || /Android|iPhone|iPad|iPod|Windows Phone|IEMobile/i.test(agent)) return true;
  // UA-CH's mobile=false alone also describes Android tablets. Do not convert
  // that absence into a desktop fact, nor use viewport or input-device guesses.
  if (hints?.mobile === false && /^(Windows|macOS|Linux|Chrome OS)$/i.test(hints?.platform || '')) return false;
  return null;
}

export function createDisplayObservation(platform = globalThis) {
  let lastScreen, lastOrientation, portraitAngle = null, naturalPortrait;
  return () => {
    const navigator = platform.navigator || {};
    const screen = platform.screen;
    const orientation = screen?.orientation;
    if (screen !== lastScreen || orientation !== lastOrientation) {
      lastScreen = screen;
      lastOrientation = orientation;
      portraitAngle = null;
      naturalPortrait = undefined;
    }
    const result = {display_orientation: null, display_is_handheld: handheld(navigator)};
    const angle = quarterTurn(orientation?.angle);
    const type = orientation?.type;
    if (types.has(type) && angle !== null) {
      const portrait = type.startsWith('portrait-');
      const nextNaturalPortrait = portrait === (angle % 180 === 0);
      if (naturalPortrait !== nextNaturalPortrait) portraitAngle = null;
      naturalPortrait = nextNaturalPortrait;
      if (portrait) {
        const primary = type === 'portrait-primary';
        portraitAngle = (angle + (primary ? 0 : 180)) % 360;
        result.display_orientation = primary ? 'portrait' : 'portrait_flipped';
      } else {
        // A landscape-native display can assign either 90 or 270 to its
        // portrait-primary type in existing browsers. Observe that reference
        // before claiming where a portrait steering edge lies.
        if (naturalPortrait) portraitAngle = 0;
        const relative = portraitAngle === null ? null : (angle - portraitAngle + 360) % 360;
        result.display_orientation = relative === 90 ? 'landscape_right'
          : relative === 270 ? 'landscape_left' : null;
      }
      return result;
    }
    // Legacy Safari's angle is defined against the upright iPhone/iPad. Do not
    // apply that assumption to an unidentified or naturally landscape device.
    const agent = typeof navigator.userAgent === 'string' ? navigator.userAgent : '';
    if (/iPhone|iPad|iPod/i.test(agent)) {
      result.display_orientation = ({0: 'portrait', 90: 'landscape_right',
        180: 'portrait_flipped', 270: 'landscape_left'})[quarterTurn(platform.orientation)] || null;
    }
    return result;
  };
}
