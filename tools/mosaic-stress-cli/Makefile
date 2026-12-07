PYTHON ?= python3

.PHONY: install test help

install:
	$(PYTHON) -m pip install -e .

test:
	$(PYTHON) -m unittest discover -s tests -v

help:
	$(PYTHON) -m mosaic_stress --help
