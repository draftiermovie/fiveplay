"""The seven guns, the crossbow, launcher and shield, their attachments, the knife, grenades and the
first-person arms. In metres; the origin is the top of the grip, where the
hand closes, and the barrel points along +Z."""
from kit import Model


def grip(m, mat="polymer", at=(0, 0, 0), length=0.105, slant=0.028):
    m.push(at)
    m.plate(mat, [(-0.022, 0.012), (0.026, 0.012), (0.022 - slant * 0.4, -length * 0.45), (0.026 - slant, -length), (-0.024 - slant, -length + 0.006), (-0.018 - slant * 0.5, -length * 0.4)], 0.031, bevel=0.006)
    for i in range(4):
        y = -0.03 - i * 0.016
        z = -0.001 + slant * y / length
        m.box("gunmetal", (0, y, z), (0.0335, 0.006, 0.03), bevel=0.001)
    m.pop()


def trigger(m, z=0.045, y=0.0, length=0.05):
    m.box("gunmetal", (0, y - 0.034, z), (0.009, 0.004, length), bevel=0.001)
    m.box("gunmetal", (0, y - 0.017, z + length / 2), (0.009, 0.036, 0.004), bevel=0.001)
    m.box("steel", (0, y - 0.012, z - 0.006), (0.006, 0.024, 0.005), rot=(-14, 0, 0), bevel=0.001)


def rail(m, y, start, end, width=0.02):
    m.box("gunmetal", (0, y + 0.003, (start + end) / 2), (width * 0.7, 0.006, end - start))
    n = max(2, round((end - start) / 0.017))
    step = (end - start) / n
    for i in range(n):
        m.box("gunmetal", (0, y + 0.008, start + step * (i + 0.5)), (width, 0.006, step * 0.6), bevel=0.0012)


def sights(m, y, rear, front):
    for x in (-0.008, 0.008):
        m.box("polymer", (x, y + 0.010, rear), (0.005, 0.020, 0.009), bevel=0.001)
    m.box("polymer", (0, y + 0.004, rear), (0.021, 0.008, 0.012), bevel=0.001)
    m.box("polymer", (0, y + 0.004, front), (0.016, 0.008, 0.012), bevel=0.001)
    m.box("accent", (0, y + 0.013, front), (0.0035, 0.015, 0.005))


def barrel(m, y, start, end, r=0.0095, muzzle=0.05, r_muzzle=0.0145):
    m.tube("steel", (0, y, (start + end) / 2), r, end - start, sides=10)
    if muzzle:
        z = end + muzzle / 2 - 0.004
        m.tube("gunmetal", (0, y, z), r_muzzle, muzzle, sides=10, hole=r_muzzle * 0.55)
        for i in range(2):
            m.box("polymer", (0, y, z - 0.008 + i * 0.016), (r_muzzle * 2.04, 0.007, 0.007))


def bolts(m, points, x, r=0.0042):
    for z, y in points:
        for s in (-1, 1):
            m.tube("steel", (s * x, y, z), r, 0.004, axis="x", sides=6)


def port(m, x, y, z, size=(0.018, 0.06)):
    """The ejection port, on the right."""
    m.box("steel", (-x, y, z), (0.004, *size), bevel=0.001)
    m.box("polymer", (-x - 0.0015, y - size[0] * 0.75, z), (0.004, size[0] * 0.4, size[1] * 1.05), bevel=0.001)


def assault():
    m = Model("gun-assault", ao=0.05)
    m.plate("paint", [(-0.095, 0.05), (-0.095, 0.098), (-0.075, 0.108), (0.17, 0.108), (0.175, 0.05)], 0.044, bevel=0.005)
    m.plate("paint", [(-0.085, 0.052), (0.165, 0.052), (0.155, -0.004), (0.07, -0.006), (0.06, 0.008), (-0.03, 0.01), (-0.06, 0.02)], 0.036, bevel=0.004)
    m.box("gunmetal", (0, 0.053, 0.035), (0.047, 0.005, 0.24))
    port(m, 0.022, 0.082, 0.055)
    bolts(m, [(-0.055, 0.036), (0.145, 0.036), (0.03, 0.03)], 0.019)
    m.box("accent", (0.0225, 0.08, -0.045), (0.002, 0.009, 0.05))
    m.box("accent", (-0.0225, 0.08, -0.045), (0.002, 0.009, 0.05))
    grip(m)
    trigger(m)
    m.plate("gunmetal", [(0.076, 0.0), (0.136, 0.0), (0.146, -0.06), (0.166, -0.125), (0.108, -0.142), (0.088, -0.07)], 0.025, bevel=0.004)
    for i in range(3):
        m.box("polymer", (0, -0.045 - i * 0.026, 0.116 + i * 0.008), (0.028, 0.006, 0.044), rot=(16, 0, 0))
    m.tube("polymer", (0, 0.078, 0.275), 0.031, 0.2, sides=8, bevel=0.004, rot=(0, 0, 22.5))
    m.tube("gunmetal", (0, 0.078, 0.382), 0.025, 0.02, sides=8, rot=(0, 0, 22.5))
    for i in range(5):
        for s in (-1, 1):
            m.box("gunmetal", (s * 0.0285, 0.078, 0.2 + i * 0.036), (0.003, 0.013, 0.021), bevel=0.001)
    m.box("paint", (0, 0.046, 0.275), (0.03, 0.007, 0.15), bevel=0.002)
    barrel(m, 0.078, 0.38, 0.5)
    m.box("gunmetal", (0, 0.09, 0.43), (0.016, 0.03, 0.018), bevel=0.003)
    m.tube("gunmetal", (0, 0.08, -0.15), 0.014, 0.12, sides=10)
    m.plate("polymer", [(-0.135, 0.1), (-0.27, 0.104), (-0.278, -0.022), (-0.255, -0.03), (-0.205, 0.03), (-0.135, 0.05)], 0.036, bevel=0.006)
    m.box("gunmetal", (0, 0.04, -0.28), (0.034, 0.125, 0.01), bevel=0.003)
    m.box("paint", (0, 0.072, -0.2), (0.038, 0.014, 0.07), bevel=0.002)
    rail(m, 0.107, -0.08, 0.36)
    sights(m, 0.118, -0.07, 0.35)
    return m


def smg():
    m = Model("gun-smg", ao=0.05)
    m.plate("paint", [(-0.1, 0.04), (-0.1, 0.09), (-0.085, 0.1), (0.15, 0.1), (0.17, 0.085), (0.17, 0.04)], 0.046, bevel=0.006)
    m.plate("polymer", [(-0.08, 0.042), (0.13, 0.042), (0.125, 0.004), (0.06, -0.002), (-0.05, 0.012)], 0.036, bevel=0.004)
    port(m, 0.023, 0.074, 0.05, (0.016, 0.05))
    bolts(m, [(-0.06, 0.03), (0.112, 0.026)], 0.019)
    for s in (-1, 1):
        for i in range(3):
            m.box("gunmetal", (s * 0.0228, 0.07, 0.105 + i * 0.018), (0.003, 0.026, 0.008), rot=(20, 0, 0))
    grip(m, length=0.095)
    trigger(m, 0.043)
    m.plate("gunmetal", [(0.07, 0.01), (0.108, 0.01), (0.112, -0.09), (0.122, -0.165), (0.084, -0.172), (0.074, -0.09)], 0.022, bevel=0.003)
    m.box("accent", (0, -0.168, 0.103), (0.027, 0.012, 0.045), rot=(8, 0, 0), bevel=0.002)
    m.tube("polymer", (0, 0.07, 0.2), 0.026, 0.07, sides=10, bevel=0.003)
    # A stubby front handle.
    m.plate("polymer", [(0.175, 0.05), (0.215, 0.05), (0.21, -0.02), (0.185, -0.024)], 0.026, bevel=0.006)
    m.tube("gunmetal", (0, 0.07, 0.285), 0.018, 0.11, sides=10, hole=0.009, bevel=0.002)
    for i in range(3):
        m.tube("steel", (0, 0.07, 0.255 + i * 0.026), 0.0188, 0.006, sides=10)
    for x in (-0.017, 0.017):
        m.box("steel", (x, 0.072, -0.155), (0.006, 0.009, 0.13), bevel=0.001)
    m.plate("polymer", [(-0.21, 0.09), (-0.225, 0.09), (-0.232, -0.01), (-0.215, -0.012)], 0.042, bevel=0.004)
    rail(m, 0.099, -0.08, 0.14)
    sights(m, 0.11, -0.07, 0.13)
    return m


def sniper():
    m = Model("gun-sniper", ao=0.05)
    m.plate("paint", [(-0.3, 0.095), (-0.315, 0.09), (-0.32, -0.045), (-0.3, -0.05), (-0.2, 0.0), (-0.1, 0.012), (0.06, 0.004), (0.2, 0.012), (0.36, 0.034), (0.37, 0.062), (0.12, 0.068), (-0.08, 0.062), (-0.13, 0.066), (-0.16, 0.095)], 0.042, bevel=0.008)
    m.box("polymer", (0, 0.022, -0.32), (0.04, 0.135, 0.014), bevel=0.004)
    m.box("polymer", (0, 0.1, -0.225), (0.036, 0.016, 0.1), bevel=0.005)
    m.tube("gunmetal", (0, 0.082, 0.03), 0.021, 0.25, sides=12, bevel=0.002)
    port(m, 0.0205, 0.086, 0.06, (0.016, 0.07))
    m.tube("steel", (0, 0.082, -0.11), 0.013, 0.05, sides=10)
    m.tube("steel", (-0.032, 0.07, -0.085), 0.0045, 0.045, axis="x", sides=8, rot=(0, 0, 25))
    m.ball("steel", (-0.056, 0.058, -0.085), (0.018, 0.018, 0.018), detail=1)
    grip(m, length=0.1, slant=0.035)
    trigger(m, 0.045)
    m.box("gunmetal", (0, -0.022, 0.125), (0.026, 0.055, 0.075), bevel=0.004)
    m.box("accent", (0, -0.047, 0.125), (0.028, 0.006, 0.077), bevel=0.001)
    m.tube("steel", (0, 0.082, 0.36), 0.0145, 0.42, r2=0.0105, sides=12)
    for i in range(6):
        m.tube("gunmetal", (0, 0.082, 0.2 + i * 0.035), 0.0165, 0.012, sides=12)
    m.tube("gunmetal", (0, 0.082, 0.6), 0.019, 0.075, sides=8, hole=0.009, bevel=0.003)
    for i in range(3):
        m.box("polymer", (0, 0.082, 0.578 + i * 0.02), (0.0395, 0.012, 0.008))
    # Its own long scope.
    for z in (-0.02, 0.09):
        m.box("polymer", (0, 0.112, z), (0.018, 0.026, 0.018), bevel=0.002)
        m.tube("polymer", (0, 0.135, z), 0.0205, 0.016, sides=12)
    m.tube("gunmetal", (0, 0.135, 0.035), 0.016, 0.22, sides=14)
    m.tube("gunmetal", (0, 0.135, 0.175), 0.017, 0.08, r2=0.026, sides=14)
    m.tube("gunmetal", (0, 0.135, 0.225), 0.026, 0.03, sides=14, hole=0.021)
    m.tube("lens", (0, 0.135, 0.218), 0.0215, 0.004, sides=14)
    m.tube("gunmetal", (0, 0.135, -0.1), 0.021, 0.06, sides=14, bevel=0.002)
    m.tube("lens", (0, 0.135, -0.131), 0.0165, 0.003, sides=14)
    m.tube("polymer", (0, 0.158, 0.035), 0.011, 0.02, axis="y", sides=10, bevel=0.002)
    m.tube("polymer", (-0.022, 0.135, 0.035), 0.011, 0.02, axis="x", sides=10, bevel=0.002)
    # Folded bipod.
    for s in (-1, 1):
        m.tube("gunmetal", (s * 0.016, 0.022, 0.3), 0.005, 0.16, sides=8, rot=(4, 0, 0))
        m.tube("polymer", (s * 0.016, 0.015, 0.215), 0.007, 0.02, sides=8)
    return m


def shotgun():
    m = Model("gun-shotgun", ao=0.05)
    m.plate("paint", [(-0.09, 0.03), (-0.095, 0.09), (-0.07, 0.112), (0.13, 0.112), (0.15, 0.1), (0.15, 0.012), (0.05, 0.0), (-0.04, 0.006)], 0.05, bevel=0.007)
    port(m, 0.025, 0.08, 0.06, (0.022, 0.075))
    m.box("steel", (0, 0.004, 0.105), (0.026, 0.012, 0.07), bevel=0.002)
    bolts(m, [(-0.055, 0.035), (0.13, 0.03), (0.02, 0.03)], 0.026, 0.005)
    # Shells held on the left side.
    for i in range(5):
        z = -0.04 + i * 0.026
        m.tube("accent", (0.034, 0.066, z), 0.0098, 0.044, axis="y", sides=10)
        m.tube("brass", (0.034, 0.038, z), 0.0106, 0.014, axis="y", sides=10)
    m.box("polymer", (0.03, 0.06, 0.012), (0.012, 0.016, 0.135), bevel=0.003)
    grip(m, "wood", length=0.1)
    trigger(m, 0.045, 0.004)
    m.plate("wood", [(-0.085, 0.085), (-0.15, 0.076), (-0.28, 0.07), (-0.29, -0.05), (-0.27, -0.055), (-0.15, 0.01), (-0.085, 0.03)], 0.04, bevel=0.01, segments=2)
    m.box("polymer", (0, 0.009, -0.29), (0.04, 0.125, 0.016), bevel=0.005)
    m.tube("steel", (0, 0.092, 0.31), 0.0165, 0.36, sides=12, hole=0.012)
    m.tube("gunmetal", (0, 0.052, 0.285), 0.0145, 0.3, sides=12)
    m.tube("steel", (0, 0.052, 0.44), 0.016, 0.02, sides=12, bevel=0.003)
    m.box("gunmetal", (0, 0.073, 0.41), (0.022, 0.05, 0.016), bevel=0.004)
    m.tube("wood", (0, 0.055, 0.265), 0.029, 0.14, sides=10, bevel=0.006)
    for i in range(6):
        m.tube("polymer", (0, 0.055, 0.215 + i * 0.02), 0.0297, 0.006, sides=10)
    m.box("gunmetal", (0, 0.113, 0.3), (0.01, 0.005, 0.32))
    m.ball("accent", (0, 0.121, 0.475), (0.008, 0.01, 0.01), detail=1)
    rail(m, 0.111, -0.06, 0.12)
    return m


def sidearm():
    m = Model("gun-sidearm", ao=0.04)
    m.plate("paint", [(-0.055, 0.03), (-0.062, 0.062), (-0.05, 0.072), (0.135, 0.072), (0.143, 0.06), (0.143, 0.03)], 0.029, bevel=0.004)
    m.plate("polymer", [(-0.05, 0.031), (0.135, 0.031), (0.132, 0.012), (0.075, 0.006), (0.06, 0.004), (-0.03, 0.002), (-0.062, 0.02)], 0.025, bevel=0.003)
    grip(m, length=0.115, slant=0.03)
    m.box("gunmetal", (0, -0.119, -0.03), (0.034, 0.01, 0.055), rot=(-4, 0, 0), bevel=0.003)
    trigger(m, 0.045, 0.004, 0.048)
    for s in (-1, 1):
        for i in range(5):
            m.box("gunmetal", (s * 0.0142, 0.05, -0.045 + i * 0.009), (0.002, 0.03, 0.004), rot=(12, 0, 0))
        m.box("accent", (s * 0.0142, 0.05, 0.1), (0.002, 0.008, 0.045))
    m.box("steel", (-0.008, 0.066, 0.03), (0.016, 0.014, 0.045), bevel=0.002)
    m.tube("steel", (0, 0.052, 0.145), 0.0095, 0.02, sides=12, hole=0.006)
    m.tube("gunmetal", (0, 0.022, 0.134), 0.006, 0.012, sides=8)
    m.box("polymer", (0, 0.076, -0.045), (0.022, 0.01, 0.01), bevel=0.001)
    for x in (-0.007, 0.007):
        m.box("glow", (x, 0.077, -0.0505), (0.0035, 0.0035, 0.002))
    m.box("accent", (0, 0.077, 0.128), (0.004, 0.01, 0.008))
    m.box("steel", (0, 0.056, -0.063), (0.01, 0.02, 0.01), rot=(-25, 0, 0), bevel=0.002)
    return m


def machinegun():
    m = Model("gun-machinegun", ao=0.06)
    m.plate("paint", [(-0.12, 0.03), (-0.12, 0.1), (-0.1, 0.118), (0.17, 0.118), (0.19, 0.1), (0.19, 0.02), (0.05, 0.0), (-0.05, 0.008)], 0.058, bevel=0.007)
    m.plate("gunmetal", [(-0.08, 0.116), (-0.07, 0.132), (0.12, 0.132), (0.14, 0.116)], 0.05, bevel=0.005)
    bolts(m, [(-0.08, 0.04), (0.16, 0.04), (0.16, 0.098), (-0.08, 0.098)], 0.03, 0.006)
    port(m, 0.029, 0.066, 0.1, (0.022, 0.07))
    grip(m, length=0.11)
    trigger(m, 0.046, 0.002)
    # The belt box, and the belt climbing into the left side.
    m.box("ammo", (0.03, -0.055, 0.12), (0.1, 0.11, 0.11), bevel=0.008)
    m.box("gunmetal", (0.03, 0.003, 0.12), (0.104, 0.012, 0.114), bevel=0.003)
    m.box("accent", (0.081, -0.055, 0.12), (0.002, 0.03, 0.07))
    for i in range(6):
        t = i / 5
        m.tube("brass", (0.066 - 0.03 * t * t, 0.018 + 0.075 * t, 0.1), 0.0062, 0.05, sides=8)
        m.tube("steel", (0.066 - 0.03 * t * t, 0.018 + 0.075 * t, 0.136), 0.0058, 0.022, r2=0.001, sides=8)
    m.tube("gunmetal", (0, 0.078, 0.29), 0.034, 0.2, sides=10, bevel=0.004)
    for i in range(4):
        for a in (-1, 1):
            m.box("polymer", (a * 0.032, 0.084, 0.22 + i * 0.046), (0.006, 0.022, 0.028), bevel=0.002)
        m.box("polymer", (0, 0.111, 0.22 + i * 0.046), (0.022, 0.004, 0.028), bevel=0.001)
    m.tube("steel", (0, 0.078, 0.47), 0.0135, 0.18, sides=12)
    m.tube("gunmetal", (0, 0.078, 0.575), 0.019, 0.06, r2=0.025, sides=12, hole=0.013)
    m.tube("gunmetal", (0, 0.04, 0.38), 0.008, 0.16, sides=8)
    # Carrying handle.
    m.box("gunmetal", (0, 0.135, 0.2), (0.014, 0.05, 0.014), bevel=0.002)
    m.tube("polymer", (0, 0.162, 0.16), 0.0125, 0.12, sides=10, bevel=0.003)
    for s in (-1, 1):
        m.tube("steel", (s * 0.026, 0.024, 0.4), 0.0055, 0.2, sides=8, rot=(5, 0, 0))
        m.box("polymer", (s * 0.026, 0.034, 0.297), (0.014, 0.012, 0.028), bevel=0.003)
    m.plate("polymer", [(-0.115, 0.1), (-0.29, 0.1), (-0.3, -0.035), (-0.275, -0.04), (-0.22, 0.02), (-0.115, 0.04)], 0.044, bevel=0.008)
    m.box("gunmetal", (0, 0.034, -0.3), (0.042, 0.135, 0.012), bevel=0.004)
    rail(m, 0.131, -0.065, 0.11)
    sights(m, 0.142, -0.058, 0.1)
    return m


def burst():
    """A bullpup: the magazine sits behind the grip."""
    m = Model("gun-burst", ao=0.05)
    m.plate("paint", [(-0.27, 0.095), (-0.285, 0.085), (-0.285, -0.045), (-0.27, -0.055), (-0.17, -0.05), (-0.06, -0.01), (-0.03, 0.01), (0.05, 0.01), (0.09, -0.012), (0.2, -0.004), (0.26, 0.035), (0.26, 0.09), (0.2, 0.108), (-0.2, 0.108)], 0.05, bevel=0.009)
    m.plate("polymer", [(-0.24, 0.07), (-0.24, 0.02), (-0.08, 0.02), (-0.03, 0.05), (0.1, 0.05), (0.2, 0.03), (0.23, 0.05), (0.22, 0.066), (0.1, 0.078)], 0.055, bevel=0.003)
    m.box("polymer", (0, 0.022, -0.285), (0.046, 0.13, 0.014), bevel=0.004)
    grip(m, length=0.098)
    trigger(m, 0.045, 0.01)
    m.plate("gunmetal", [(-0.165, -0.04), (-0.105, -0.025), (-0.09, -0.13), (-0.15, -0.14)], 0.027, bevel=0.004)
    m.box("accent", (0, -0.133, -0.12), (0.031, 0.01, 0.062), rot=(-9, 0, 0), bevel=0.002)
    port(m, 0.027, 0.045, -0.14, (0.016, 0.055))
    # Three bore lights: one for each round of a burst.
    for s in (-1, 1):
        for i in range(3):
            m.box("glow", (s * 0.0278, 0.058, 0.12 + i * 0.024), (0.0025, 0.008, 0.014))
    m.tube("gunmetal", (0, 0.068, 0.29), 0.022, 0.08, sides=8, bevel=0.003, rot=(0, 0, 22.5))
    barrel(m, 0.068, 0.3, 0.41, r=0.011, muzzle=0.055, r_muzzle=0.017)
    # The raised sight bridge.
    for z in (-0.07, 0.1):
        m.box("polymer", (0, 0.118, z), (0.02, 0.026, 0.03), bevel=0.003)
    rail(m, 0.128, -0.1, 0.13)
    sights(m, 0.139, -0.09, 0.12)
    return m


def crossbow():
    m = Model("gun-crossbow", ao=0.05)
    m.plate("paint", [(-0.1, 0.03), (-0.1, 0.075), (0.36, 0.075), (0.37, 0.045), (0.2, 0.036), (0.08, 0.004), (-0.04, 0.008)], 0.036, bevel=0.006)
    for x in (-0.011, 0.011):
        m.box("gunmetal", (x, 0.079, 0.15), (0.008, 0.009, 0.42), bevel=0.001)
    grip(m)
    trigger(m, 0.045, 0.004)
    m.plate("polymer", [(-0.095, 0.072), (-0.24, 0.076), (-0.29, 0.07), (-0.295, -0.05), (-0.27, -0.055), (-0.2, 0.012), (-0.095, 0.034)], 0.034, bevel=0.007)
    m.box("gunmetal", (0, 0.01, -0.295), (0.036, 0.125, 0.012), bevel=0.004)
    bolts(m, [(-0.05, 0.05), (0.09, 0.05), (0.24, 0.055)], 0.019)
    m.box("accent", (0.0185, 0.056, 0.17), (0.002, 0.008, 0.08))
    m.box("accent", (-0.0185, 0.056, 0.17), (0.002, 0.008, 0.08))
    # The bow: two limbs sweeping back, with a wheel at each tip.
    m.box("gunmetal", (0, 0.062, 0.375), (0.085, 0.04, 0.045), bevel=0.006)
    for s in (-1, 1):
        for i, (x, z, a) in enumerate(((0.075, 0.372, 10), (0.135, 0.355, 22), (0.187, 0.326, 36))):
            m.box("polymer" if i else "paint", (s * x, 0.062, z), (0.072, 0.03 - i * 0.004, 0.014), rot=(0, s * a, 0), bevel=0.003)
        m.tube("steel", (s * 0.213, 0.062, 0.303), 0.021, 0.014, axis="y", sides=14, bevel=0.002)
        m.tube("accent", (s * 0.213, 0.062, 0.303), 0.009, 0.018, axis="y", sides=10)
        # The string, drawn back to the latch.
        import math
        dx, dz = 0.205, 0.303 - 0.02
        m.box("steel", (s * dx / 2, 0.088, 0.02 + dz / 2), (0.0035, 0.0035, math.hypot(dx, dz)), rot=(0, s * math.degrees(math.atan2(dx, dz)), 0))
    m.box("gunmetal", (0, 0.09, 0.01), (0.026, 0.02, 0.03), bevel=0.003)
    # The bolt waiting on the rail.
    m.tube("wood", (0, 0.09, 0.2), 0.0052, 0.36, sides=8)
    m.tube("steel", (0, 0.09, 0.4), 0.0085, 0.045, r2=0.001, sides=6)
    for x in (-0.009, 0.009):
        m.box("accent", (x, 0.09, 0.05), (0.013, 0.0025, 0.05))
    # Stirrup and a raised sight.
    for x in (-0.03, 0.03):
        m.box("steel", (x, 0.045, 0.43), (0.007, 0.007, 0.075), bevel=0.001)
    m.box("steel", (0, 0.045, 0.468), (0.067, 0.007, 0.007), bevel=0.001)
    m.box("polymer", (0, 0.105, -0.045), (0.02, 0.05, 0.03), bevel=0.003)
    rail(m, 0.128, -0.085, 0.06)
    sights(m, 0.139, -0.075, 0.05)
    return m


def launcher():
    m = Model("gun-launcher", ao=0.05)
    m.plate("paint", [(-0.1, 0.03), (-0.105, 0.09), (-0.08, 0.115), (0.06, 0.115), (0.07, 0.03), (0.05, 0.0), (-0.04, 0.006)], 0.052, bevel=0.007)
    grip(m)
    trigger(m, 0.045, 0.004)
    # The drum: six chambers around the axle, one in line with the barrel.
    m.tube("gunmetal", (0, 0.045, 0.14), 0.068, 0.11, sides=18, bevel=0.005)
    import math
    for i in range(6):
        a = math.radians(90 + i * 60)
        x, y = 0.043 * math.cos(a), 0.045 + 0.043 * math.sin(a)
        m.tube("polymer", (x, y, 0.198), 0.0195, 0.008, sides=12)
        m.ball("brass", (x, y, 0.2), (0.028, 0.028, 0.016), detail=1)
        b = math.radians(60 + i * 60)
        m.box("paint", (0.0665 * math.cos(b), 0.045 + 0.0665 * math.sin(b), 0.14), (0.02, 0.008, 0.085), rot=(0, 0, 60 + i * 60 + 90), bevel=0.002)
    m.tube("steel", (0, 0.045, 0.14), 0.012, 0.135, sides=10)
    m.box("paint", (0, 0.124, 0.14), (0.03, 0.02, 0.17), bevel=0.005)
    m.box("gunmetal", (0, 0.05, 0.215), (0.05, 0.13, 0.022), bevel=0.006)
    m.tube("gunmetal", (0, 0.088, 0.33), 0.027, 0.23, sides=16, hole=0.021, bevel=0.002)
    for z in (0.24, 0.435):
        m.tube("polymer", (0, 0.088, z), 0.031, 0.022, sides=16, hole=0.021, bevel=0.003)
    m.tube("accent", (0, 0.088, 0.41), 0.0278, 0.008, sides=16)
    # A handle under the barrel.
    m.box("polymer", (0, 0.05, 0.3), (0.028, 0.02, 0.1), bevel=0.004)
    m.plate("polymer", [(0.275, 0.045), (0.32, 0.045), (0.312, -0.055), (0.285, -0.058)], 0.028, bevel=0.007)
    m.tube("gunmetal", (0, 0.07, -0.15), 0.013, 0.12, sides=10)
    m.plate("polymer", [(-0.17, 0.1), (-0.27, 0.1), (-0.278, -0.02), (-0.255, -0.026), (-0.215, 0.035), (-0.17, 0.045)], 0.04, bevel=0.007)
    m.box("hazard", (0.0265, 0.075, -0.02), (0.002, 0.018, 0.06))
    m.box("hazard", (-0.0265, 0.075, -0.02), (0.002, 0.018, 0.06))
    rail(m, 0.132, -0.06, 0.2)
    sights(m, 0.143, -0.05, 0.19)
    return m


def shield():
    """Origin: the handle on its back; the plate stands ahead of the hand and
    towards the middle of the body."""
    m = Model("gun-shield", ao=0.08)
    import math
    cx, lo, hi = 0.13, -0.62, 0.42
    slit = (0.16, 0.31)
    for i in range(5):
        a = (i - 2) * 11
        side = (i > 2) - (i < 2)
        x = cx + side * (0, 0.114, 0.224)[abs(i - 2)]
        z = 0.17 - (0, 0.011, 0.043)[abs(i - 2)]
        m.push((x, 0, z), (0, a, 0))
        edge = 0.045 if abs(i - 2) == 2 else 0
        # Below and above the window; the outer slats run past it.
        if i in (1, 2, 3):
            m.box("paint", (0, (lo + slit[0]) / 2, 0), (0.117, slit[0] - lo, 0.016), bevel=0.003)
            m.box("paint", (0, (hi + slit[1]) / 2, 0), (0.117, hi - slit[1], 0.016), bevel=0.003)
            m.box("gunmetal", (0, slit[0] - 0.008, 0.004), (0.118, 0.018, 0.022), bevel=0.003)
            m.box("gunmetal", (0, slit[1] + 0.008, 0.004), (0.118, 0.018, 0.022), bevel=0.003)
            m.box("steel", (0, (slit[0] + slit[1]) / 2, 0.002), (0.004, slit[1] - slit[0], 0.006))
        else:
            m.box("paint", (0, (lo + hi) / 2, 0), (0.117, hi - lo - edge * 2, 0.016), bevel=0.003)
            s = -1 if i == 0 else 1
            m.box("gunmetal", (s * 0.058, (lo + hi) / 2, 0), (0.014, hi - lo - edge * 2, 0.026), bevel=0.004)
        for y in (lo + edge, hi - edge):
            m.box("gunmetal", (0, y, 0), (0.118, 0.018, 0.026), bevel=0.004)
        m.box("accent", (0, -0.02, 0.0095), (0.117, 0.03, 0.002))
        m.box("hazard" if i % 2 else "polymer", (0, lo + edge + 0.05, 0.0095), (0.117, 0.05, 0.002))
        m.pop()
    for x in (cx - 0.17, cx + 0.17):
        for y in (-0.5, -0.2, 0.36):
            m.tube("steel", (x, y, 0.148), 0.011, 0.02, sides=8)
    # Behind it: the handle, on two brackets, and an arm strap.
    m.tube("polymer", (0, -0.045, 0.0), 0.016, 0.11, axis="y", sides=10, bevel=0.003)
    for y in (0.02, -0.11):
        m.box("gunmetal", (0.01, y, 0.07), (0.03, 0.016, 0.17), bevel=0.003)
    m.box("polymer", (cx + 0.05, -0.06, 0.12), (0.2, 0.05, 0.02), bevel=0.006)
    return m


def scope():
    """Origin: on the rail."""
    m = Model("attach-scope", ao=0.04)
    for z in (-0.03, 0.03):
        m.box("polymer", (0, 0.011, z), (0.022, 0.022, 0.014), bevel=0.002)
        m.tube("polymer", (0, 0.034, z), 0.0185, 0.013, sides=14)
    m.tube("gunmetal", (0, 0.034, 0), 0.0145, 0.12, sides=14)
    m.tube("gunmetal", (0, 0.034, 0.075), 0.015, 0.04, r2=0.022, sides=14)
    m.tube("gunmetal", (0, 0.034, 0.103), 0.022, 0.022, sides=14, hole=0.018)
    m.tube("lens", (0, 0.034, 0.099), 0.0185, 0.003, sides=14)
    m.tube("gunmetal", (0, 0.034, -0.072), 0.019, 0.035, sides=14, bevel=0.002)
    m.tube("lens", (0, 0.034, -0.0905), 0.015, 0.003, sides=14)
    m.tube("accent", (0, 0.034, -0.052), 0.0195, 0.004, sides=14)
    m.tube("polymer", (0, 0.054, 0), 0.009, 0.014, axis="y", sides=10, bevel=0.002)
    m.tube("polymer", (-0.02, 0.034, 0), 0.009, 0.014, axis="x", sides=10, bevel=0.002)
    return m


def silencer():
    """Origin: the muzzle."""
    m = Model("attach-silencer", ao=0.04)
    m.tube("gunmetal", (0, 0, 0.085), 0.0215, 0.17, sides=14, hole=0.008, bevel=0.002)
    m.tube("polymer", (0, 0, -0.004), 0.018, 0.024, sides=14)
    for i in range(3):
        m.tube("polymer", (0, 0, 0.04 + i * 0.05), 0.0222, 0.008, sides=14)
    return m


def magazine():
    """A drum that hangs under the magazine well. Origin: its top."""
    m = Model("attach-magazine", ao=0.05)
    m.box("gunmetal", (0, -0.03, 0), (0.03, 0.06, 0.05), bevel=0.003)
    for s in (-1, 1):
        m.tube("polymer", (s * 0.036, -0.09, 0), 0.044, 0.058, sides=16, bevel=0.005)
        m.tube("gunmetal", (s * 0.036, -0.09, -0.03), 0.03, 0.006, sides=16)
        m.tube("accent", (s * 0.036, -0.09, -0.034), 0.008, 0.004, sides=10)
    return m


def knife():
    """Origin: the middle of the handle; the blade points along +Z."""
    m = Model("knife", ao=0.03)
    m.plate("polymer", [(-0.065, 0.014), (-0.07, -0.02), (-0.055, -0.024), (-0.03, -0.014), (0.02, -0.018), (0.062, -0.014), (0.062, 0.018), (0, 0.02)], 0.026, bevel=0.005)
    for i in range(4):
        m.box("accent", (0, 0.002, -0.035 + i * 0.024), (0.0275, 0.024, 0.006), bevel=0.001)
    m.box("gunmetal", (0, 0.002, 0.07), (0.024, 0.066, 0.012), bevel=0.003)
    # Blade: thick spine, thin edge.
    back = [(0.075, 0.02), (0.24, 0.02), (0.31, -0.004)]
    edge = [(0.075, -0.024), (0.22, -0.026), (0.285, -0.018)]
    verts = []
    for (z, y), (ze, ye) in zip(back, edge):
        w = 0.0045 if z < 0.3 else 0.0008
        verts += [(w, y, z), (-w, y, z), (0.0004, ye, ze), (-0.0004, ye, ze)]
    faces = []
    for a in (0, 4):
        b = a + 4
        faces += [(a, b, b + 2, a + 2), (a + 1, a + 3, b + 3, b + 1), (a, a + 1, b + 1, b), (a + 2, b + 2, b + 3, a + 3)]
    faces += [(0, 2, 3, 1), (8, 9, 11, 10)]
    m.mesh("steel", verts, faces, flat=True)
    return m


def grenade(kind):
    """Origin: the middle."""
    m = Model(f"grenade-{kind}", ao=0.05)
    if kind == "frag":
        m.ball("ammo", (0, -0.01, 0), (0.115, 0.13, 0.115), detail=2)
        for i in range(3):
            m.tube("gunmetal", (0, -0.045 + i * 0.035, 0), 0.0585 - abs(i - 1) * 0.006, 0.007, axis="y", sides=14)
    else:
        body = "armour" if kind == "smoke" else "gunmetal"
        band = "team" if kind == "smoke" else "hazard"
        m.tube(body, (0, -0.012, 0), 0.044, 0.125, axis="y", sides=14, bevel=0.006)
        m.tube(band, (0, 0.012, 0), 0.0448, 0.022, axis="y", sides=14)
        for i in range(3):
            m.tube("polymer", (0, -0.055 + i * 0.016, 0), 0.0445, 0.005, axis="y", sides=14)
    m.tube("steel", (0, 0.063, 0), 0.019, 0.03, axis="y", sides=10, bevel=0.002)
    m.box("steel", (0.006, 0.081, 0), (0.05, 0.007, 0.018), bevel=0.001)
    m.box("steel", (0.036, 0.048, 0), (0.006, 0.07, 0.016), rot=(0, 0, 14), bevel=0.001)
    m.tube("brass", (-0.03, 0.068, 0), 0.014, 0.004, sides=10)
    return m


def shell():
    """What the launcher fires. Origin: the middle; it flies along +Z."""
    m = Model("grenade-shell", ao=0.04)
    m.tube("brass", (0, 0, -0.03), 0.032, 0.06, sides=14, bevel=0.003)
    m.tube("accent", (0, 0, 0.004), 0.0325, 0.01, sides=14)
    m.ball("ammo", (0, 0, 0.015), (0.062, 0.062, 0.075), detail=2)
    return m


def bolt():
    """A crossbow bolt. Origin: its tip; it flies along +Z."""
    m = Model("bolt", ao=0.03)
    m.tube("wood", (0, 0, -0.22), 0.0065, 0.36, sides=8)
    m.tube("steel", (0, 0, -0.02), 0.011, 0.045, r2=0.001, sides=6)
    for a in (0, 120, 240):
        m.push((0, 0, -0.36), (0, 0, a))
        m.box("accent", (0, 0.014, 0), (0.003, 0.022, 0.07))
        m.pop()
    m.tube("glow", (0, 0, -0.405), 0.0075, 0.012, sides=8)
    return m


def finger(m, points, r=0.0095, mat="glove"):
    """A row of joints between points; plainer when `m.far` is set."""
    from mathutils import Vector
    pts = [Vector(p) for p in points]
    for a, b in zip(pts, pts[1:]):
        d = b - a
        e = d.to_track_quat("Z", "Y").to_euler()
        import math
        m.tube(mat, (a + b) / 2, r, d.length + r * 0.9, sides=5 if m.far else 8, bevel=0 if m.far else r * 0.35, rot=[math.degrees(x) for x in e])


def forearm(m, wrist, elbow, band):
    from mathutils import Vector
    import math
    w, e = Vector(wrist), Vector(elbow)
    d = e - w
    rot = [math.degrees(x) for x in d.to_track_quat("Z", "Y").to_euler()]
    m.push(w, rot)
    n = d.length
    m.tube("glove", (0, 0, 0.012), 0.031, 0.05, r2=0.034, sides=12, bevel=0.004)
    m.tube(band, (0, 0, 0.04), 0.0365, 0.012, sides=12, bevel=0.002)
    m.tube("suit", (0, 0, 0.04 + n * 0.5), 0.035, n, r2=0.055, sides=10 if m.far else 14)
    for z, r in ((0.075, 0.040), (0.21, 0.048)):
        m.tube("polymer", (0, 0, z), r, 0.014, sides=10 if m.far else 14, bevel=0 if m.far else 0.002)
    # Armour plate along the outside of the arm.
    m.box("armour", (0, 0.036, 0.145), (0.056, 0.022, 0.16), rot=(-4, 0, 0), top=(0.7, 0.88), bevel=0.006)
    m.box("armour-dark", (0, 0.048, 0.145), (0.02, 0.006, 0.09), rot=(-4, 0, 0), bevel=0.001)
    m.pop()


def right_arm(name="view-arm-right", elbow=(-0.1, -0.2, -0.36), band="accent", far=False):
    """The hand around the grip, in the guns' own space."""
    m = Model(name, ao=0.05)
    m.far = far
    m.ball("glove", (-0.018, -0.028, -0.034), (0.052, 0.085, 0.066), detail=1 if far else 2)
    m.box("armour-dark", (-0.04, -0.022, -0.04), (0.014, 0.05, 0.042), rot=(0, 20, 0), bevel=0.005)
    for i in range(3):
        y = -0.03 - i * 0.0205
        z = -i * 0.006
        finger(m, [(-0.03, y, -0.012 + z), (-0.027, y, 0.022 + z), (-0.005, y - 0.002, 0.036 + z), (0.02, y - 0.003, 0.022 + z)], 0.0102)
    finger(m, [(-0.03, -0.006, -0.012), (-0.026, -0.004, 0.026), (-0.01, -0.01, 0.046)], 0.0098)
    finger(m, [(-0.005, 0.006, -0.045), (0.021, 0.004, -0.018), (0.025, 0.002, 0.014)], 0.0105)
    forearm(m, (-0.026, -0.046, -0.066), elbow, band)
    return m


def left_arm(name="view-arm-left", elbow=(0.2, -0.24, -0.27), band="accent", far=False):
    """The palm under the handguard. Origin: the handguard's underside."""
    m = Model(name, ao=0.05)
    m.far = far
    m.ball("glove", (0.008, -0.022, -0.012), (0.074, 0.044, 0.088), detail=1 if far else 2)
    m.box("armour-dark", (0.022, -0.04, -0.016), (0.044, 0.014, 0.05), rot=(0, 0, 24), bevel=0.005)
    for i in range(4):
        z = -0.038 + i * 0.0205
        finger(m, [(0.004, -0.024, z), (-0.03, -0.012, z + 0.003), (-0.038, 0.016, z + 0.005), (-0.03, 0.036, z + 0.006)], 0.0098)
    finger(m, [(0.034, -0.016, -0.03), (0.042, 0.01, -0.008), (0.037, 0.036, 0.006)], 0.0108)
    forearm(m, (0.03, -0.034, -0.054), elbow, band)
    return m


GUNS = [assault, smg, sniper, shotgun, sidearm, machinegun, burst, crossbow, launcher, shield]


def all_models():
    return [f() for f in GUNS] + [
        scope(), silencer(), magazine(), knife(), right_arm(), left_arm(),
        grenade("frag"), grenade("smoke"), grenade("flash"), shell(), bolt(),
    ]
