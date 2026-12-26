'''
tetron-wm main spec (packaging and catalog requirements, WMDEB-*, WMINST-*, WMCAT-*, WMAST-*, WMNIX-*, WMNOTE-*, WMSHARE-*)
'''

from libspec import Spec
from . import packaging, catalog, constraints, assistant, nix, notifications, sharing

class MainSpec(Spec):
    def modules(self):
        return [packaging, catalog, constraints, assistant, nix, notifications, sharing]
