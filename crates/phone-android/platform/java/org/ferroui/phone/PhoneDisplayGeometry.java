package org.ferroui.phone;

/** Pure display-coordinate conversion, independent of sensors and app bounds. */
final class PhoneDisplayGeometry {
    private PhoneDisplayGeometry() {}

    static String orientation(int rotation, int width, int height) {
        if (rotation < 0 || rotation > 3 || width <= 0 || height <= 0 || width == height) return null;
        // Surface.ROTATION_0/90/180/270 are 0/1/2/3. Display.getRotation()
        // describes the compensating clockwise rendering rotation: a physical
        // counterclockwise quarter-turn reports ROTATION_90, bottom edge RIGHT.
        boolean naturalPortrait = (rotation % 2 == 0) == (height > width);
        // A naturally landscape display has no reported canonical portrait
        // steering edge. Preserve unknown instead of treating every tablet as
        // a portrait-native handset or inferring rotation from window size.
        if (!naturalPortrait) return null;
        switch (rotation) {
            case 0: return "portrait";
            case 1: return "landscape_right";
            case 2: return "portrait_flipped";
            case 3: return "landscape_left";
            default: return null;
        }
    }
}
