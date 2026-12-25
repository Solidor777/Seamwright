# Contacts with solids that fade in and out

## Intent

Some cloth draped over a cube, and some cloth pinned to a sphere, never comes to rest, so Simulate does not go to sleep. The owner asked for cloth that drapes well in every mode and for pins that hold. This design removes the cause.

## Cause

The cloth's edges and triangles have contacts of their own with a solid, so that a cube's edge does not show through between two vertices. Such a contact is made when the deepest point of the edge or triangle lies deeper than its boundary, and it carries its whole push the moment it appears. The energy jumps each time a contact appears or vanishes. Over four seconds of a drape that does not rest, the jumps add up to over a thousand times what damping removes. That is an upper bound on what reaches the motion. Two contacts without the jump let every measured drape and pin rest; one that keeps a jump does not.

## Behaviour

- Drapes over a cube and pins on a sphere come to rest in Normal, Fitting and Animation.
- A cube's edges stay covered, as they are today.
- Sliding is unchanged.

## Method

The contact of an edge or triangle stays at its deepest point. Its push is multiplied by a smooth weight that is 0 where the point is no deeper than the element's boundary and 1 from 0.5 mm deeper. With t the contact distance, d the distance of the deepest point, e how much deeper it is than the boundary, and g the cubic smoothstep:

    energy = stiffness x mass x (g(e / 0.5 mm) x (t - d))^2 / 2, for d < t

Force and matrix come from this energy, the matrix in Gauss-Newton form so that it stays positive. The friction of the contact fades with it. The idea is the mollifier of Li et al. 2020 (Incremental Potential Contact), which takes a contact term smoothly to zero where it degenerates.

## Approaches considered

| | rests within the limit, of 59 runs | cube edge at rest | cost |
|---|---|---|---|
| today | 54 | covered | |
| **fade (chosen)** | 59 | covered, 1.30 mm or more outside | 28 percent fewer Newton iterations a step in Fitting while landing, about the same elsewhere |
| counting rule of ppf-contact-solver | 56 | covered | as today |
| fixed sample points | 59 | up to 0.22 mm inside in Fitting | about 20 times the contacts |

## Limits

- A cone's tip can come to rest inside the cloth: 1.9 mm at one of five drop heights at 20 mm particle distance, where all five rested outside before. The owner has accepted that a sharp tip may show.
- The 0.5 mm width is the only one measured.
