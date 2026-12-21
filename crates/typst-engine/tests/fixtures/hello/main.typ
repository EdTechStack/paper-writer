#import "@tw/fixture:0.1.0": thesis

#show: thesis.with(title: "Engine fixture")

= Introduction

Mode: #sys.inputs.at("tw-mode", default: "none").

#include "chapters/two.typ"
