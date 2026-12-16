#include "../internal/libm.h"

int __signbitl(long double x)
{
	union ldshape u = {x};
	return u.i.se >> 15;
}
