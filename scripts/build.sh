#!/bin/bash

set -e

CARGO_TARGET_DIR=./ stellar contract build --package register
CARGO_TARGET_DIR=./ stellar contract build --package stbl-core
CARGO_TARGET_DIR=./ stellar contract build --package stbl-token
CARGO_TARGET_DIR=./ stellar contract build --package usst-token
CARGO_TARGET_DIR=./ stellar contract build --package yld-token
CARGO_TARGET_DIR=./ stellar contract build --package yld-splitter
CARGO_TARGET_DIR=./ stellar contract build --package asset-issuer
CARGO_TARGET_DIR=./ stellar contract build --package airdrop-asset-issuer
CARGO_TARGET_DIR=./ stellar contract build --package asset-oracle
CARGO_TARGET_DIR=./ stellar contract build --package asset-yield-distributor
CARGO_TARGET_DIR=./ stellar contract build --package contracts-upgrader
CARGO_TARGET_DIR=./ stellar contract build --package usdy-rwa-oracle
CARGO_TARGET_DIR=./ stellar contract build --package peg-fee-manager
